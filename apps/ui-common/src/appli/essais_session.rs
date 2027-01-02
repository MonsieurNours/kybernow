//! Les commandes en session, jouées sur de vrais écrans mis en page.

use super::session::Command;
use super::*;
use crate::vues::SHEET;
use crate::vues::session::{Apparatus, Codec, Guest, Link, Modal, Other, Pad as Joypad, Pan, Right, Role as Who, Session, Still, Sub};

struct Try {
    ui: Ui,
    win: Window,
    now: f64,
}

fn session() -> Session {
    let mut s = Session { name: "PC du salon".into(), ..Session::default() };
    (s.sound.has_mic, s.sound.has_camera) = (true, true);
    s.stats.latency = vec![9.0; 31];
    s.stats.bitrate = vec![50.0; 31];
    s.stats.steps = [1.0, 2.0, 0.5, 1.2, 1.5, 2.3];
    s.controls.pads = vec![Joypad { name: "Manette".into(), ..Joypad::default() }];
    s.computer.displays = vec![(2560, 1440), (1920, 1080)];
    s.computer.others = vec![Other { id: "deux".into(), name: "Mac".into(), online: true, ..Other::default() }];
    s.computer.devices = vec![Apparatus { id: "t".into(), name: "Tablette".into(), kind: "tablet", busy: false }];
    s
}

impl Try {
    fn new(place: Place, s: Session) -> Try {
        Try::sized(place, if place == Place::Desk { (1280.0, 800.0) } else { (1920.0, 1080.0) }, s)
    }
    fn sized(place: Place, size: (f32, f32), s: Session) -> Try {
        crate::i18n::force_english(false);
        let mut ui = Ui::new(place, size, World::default());
        ui.mode = Mode::Session;
        ui.set_session(s);
        let mut t = Try { ui, win: Window::new(SHEET, crate::cristal::Screen { w: size.0, h: size.1, k: 1.0, reduced: false }), now: 0.0 };
        t.wait(100.0);
        t
    }
    fn wait(&mut self, ms: f64) {
        let end = self.now + ms;
        while self.now < end {
            self.now = (self.now + 50.0).min(end);
            self.ui.frame(&mut self.win, self.now);
        }
    }
    fn send(&mut self, e: Event) {
        self.ui.event(e, &mut self.win, self.now);
        self.ui.frame(&mut self.win, self.now);
    }
    fn key(&mut self, k: Key) {
        self.send(Event::Key { key: k, ctrl: false, shift: false, repeat: false });
        self.wait(300.0);
    }
    fn at(&self, q: &str) -> (f32, f32) {
        let n = self.win.find(q);
        assert_ne!(n, NONE, "absent : {q}");
        let r = self.win.rect(n).unwrap();
        (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
    }
    fn click(&mut self, q: &str) {
        self.wait(50.0);
        let n = self.win.find(q);
        assert_ne!(n, NONE, "absent : {q}");
        self.win.reveal(n, 8.0, 8.0, None);
        self.wait(50.0);
        let (x, y) = self.at(q);
        for e in [Event::Move(x, y), Event::Down(x, y), Event::Up(x, y)] { self.send(e) }
        self.wait(300.0);
    }
    fn board(&mut self) -> &mut Board {
        self.ui.board.as_mut().unwrap()
    }
    fn open(&mut self) {
        let now = self.now;
        self.board().at(now);
        self.board().open(None);
        self.wait(600.0);
    }
    /// Ce qui a été demandé depuis la dernière fois, sans les bruits.
    fn asked(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.ui.orders).into_iter().filter_map(|o| if let Order::Session(c) = o { Some(c) } else { None }).collect()
    }
    fn update(&mut self, f: impl FnOnce(&mut Session)) {
        let mut s = self.board().session.clone();
        f(&mut s);
        self.ui.at(self.now);
        self.ui.set_session(s);
        self.wait(400.0);
    }
    /// Rien n'est posé sur l'image : aucun pixel peint.
    fn bare(&self) -> bool {
        self.win.surface.pix.data().iter().all(|b| *b == 0)
    }
    fn focus(&self) -> (String, String) {
        self.win.act(self.win.focused()).unwrap_or_default()
    }
}

#[test]
fn tout_ferme_rien_ne_couvre_l_image_et_rien_ne_se_redessine() {
    for place in [Place::Desk, Place::Tv, Place::Deck] {
        let mut t = Try::new(place, session());
        assert!(t.bare());
        t.open();
        assert!(!t.bare() && t.ui.holds_input());
        t.board().close();
        t.wait(800.0);
        assert!(t.bare() && !t.ui.holds_input(), "{place:?}");
        assert_eq!(t.ui.next(), f64::INFINITY);
        // Le pointeur passe au milieu de l'image, les mesures arrivent : toujours rien à redessiner.
        t.send(Event::Move(600.0, 500.0));
        t.board().session.stats.latency = vec![12.0; 31];
        assert!(t.ui.frame(&mut t.win, t.now + 16.0).is_empty());
        assert!(!t.win.moving());
    }
}

#[test]
fn le_bord_haut_ouvre_la_barre_et_s_eloigner_la_referme() {
    let mut t = Try::new(Place::Desk, session());
    t.send(Event::Move(640.0, 3.0));
    t.wait(200.0);
    assert!(!t.board().view.open);
    t.wait(400.0);
    assert!(t.board().view.open);
    t.send(Event::Move(640.0, 400.0));
    t.wait(500.0);
    assert!(!t.board().view.open);
    // Un panneau ouvert la retient.
    t.open();
    t.click("[data-a=pan][data-v=son]");
    t.send(Event::Move(300.0, 700.0));
    t.wait(900.0);
    assert_eq!(t.board().view.pan, Some(Pan::Sound));
    t.key(Key::Escape);
    assert_eq!((t.board().view.pan, t.board().view.open), (None, true));
    t.key(Key::Escape);
    assert!(!t.board().view.open);
}

#[test]
fn chaque_choix_devient_un_ordre() {
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click("[data-a=bascule][data-v=micro]");
    t.click("[data-a=pan][data-v=son]");
    t.click("[data-a=bascule][data-v=muet]");
    t.click("[data-v=\"voies:2\"]");
    t.click("[data-a=pan][data-v=image]");
    t.click("[data-v=\"prof:1\"]");
    t.click("[data-v=\"format:h264\"]");
    t.click("[data-v=\"hz:1\"]");
    assert_eq!(t.asked(), [Command::Mic(true), Command::Mute(true), Command::Channels(2), Command::Profile(1), Command::Format(Some(Codec::H264)), Command::Rate(1)]);
    t.click("[data-a=pan][data-v=commandes]");
    t.click("[data-a=touche][data-v=cad]");
    t.click("[data-v=\"souris:2\"]");
    assert_eq!(t.asked(), [Command::Keys("cad"), Command::Mouse(2)]);
    // Un choix impossible dit pourquoi, et ne demande rien.
    t.update(|s| s.image.refused = vec![(Codec::Av1, "Pas de carte".into())]);
    t.click("[data-a=pan][data-v=image]");
    t.click("[data-v=\"format:av1\"]");
    assert!(t.asked().is_empty());
    assert_eq!(t.board().view.toast.as_ref().map(|x| x.text.clone()), Some("Pas de carte".into()));
}

#[test]
fn le_curseur_du_debit_suit_le_pointeur() {
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click("[data-a=pan][data-v=image]");
    let r = t.win.rect(t.win.find("[data-r=debit]")).unwrap();
    let y = r[1] + r[3] / 2.0;
    t.send(Event::Move(r[0] + 40.0, y));
    t.send(Event::Down(r[0] + 40.0, y));
    t.send(Event::Move(r[0] + r[2] + 50.0, y));
    t.send(Event::Up(r[0] + r[2] + 50.0, y));
    assert_eq!(t.asked().last(), Some(&Command::Bitrate(500)));
    t.key(Key::Left);
    assert_eq!(t.asked(), [Command::Bitrate(495)]);
}

#[test]
fn a_la_manette_le_panneau_suit_le_foyer_et_retour_remonte() {
    let mut t = Try::new(Place::Tv, session());
    t.key(Key::Escape);
    assert_eq!(t.focus().0, "fermer");
    t.key(Key::Right);
    assert_eq!(t.board().view.pan, Some(Pan::Image));
    t.key(Key::Right);
    assert_eq!((t.focus().1.as_str(), t.board().view.pan), ("son", Some(Pan::Sound)));
    t.key(Key::Up);
    assert!(t.board().view.inside);
    t.key(Key::Escape);
    assert_eq!((t.board().view.pan, t.focus().1.as_str()), (None, "son"));
    t.key(Key::Left);
    t.key(Key::Enter);
    assert!(t.board().view.inside && t.board().view.pan == Some(Pan::Image));
    t.key(Key::Escape);
    t.key(Key::Escape);
    assert!(!t.board().view.open && t.bare());
}

#[test]
fn les_quatre_touches_ouvrent_et_ramenent_droit_au_jeu() {
    let mut t = Try::new(Place::Tv, session());
    let hold = |t: &mut Try, on: bool| { let now = t.now; t.board().at(now); (0..4).for_each(|i| t.board().combo(i, on)); t.wait(400.0) };
    hold(&mut t, true);
    assert!(t.board().view.open);
    // Tenues, elles ne se répètent pas.
    t.wait(1000.0);
    assert!(t.board().view.open);
    hold(&mut t, false);
    t.key(Key::Right);
    t.key(Key::Enter);
    hold(&mut t, true);
    assert!(!t.board().view.open);
    // Une question attend sa réponse.
    hold(&mut t, false);
    t.update(|s| s.question = Some(Modal::Elsewhere));
    hold(&mut t, true);
    assert!(t.board().view.modal.is_some() && !t.board().view.open);
}

#[test]
fn partir_demande_confirmation_si_quelqu_un_en_depend() {
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click(".ks-barre [data-a=fin]");
    assert_eq!(t.asked(), [Command::Leave { give_back: false }]);
    let mut s = session();
    s.share.guests = vec![Guest { name: "Nadia".into(), ..Guest::default() }];
    let mut t = Try::new(Place::Desk, s);
    t.open();
    t.click(".ks-barre [data-a=fin]");
    assert!(t.asked().is_empty() && t.board().view.pan == Some(Pan::Leave));
    t.click(".ks-pan [data-a=part]");
    assert_eq!(t.asked(), [Command::Leave { give_back: false }]);
    // Un ami choisit : partir, ou rendre l'ordinateur.
    let mut t = Try::new(Place::Desk, Session { role: Who::Friend, friend: "Sam".into(), ..session() });
    t.open();
    t.click(".ks-barre [data-v=fin]");
    t.click(".ks-pan [data-v=rend]");
    assert_eq!(t.asked(), [Command::Leave { give_back: true }]);
}

#[test]
fn une_coupure_ferme_tout_et_le_retour_se_dit() {
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click("[data-a=pan][data-v=son]");
    t.update(|s| (s.link, s.question) = (Link::Lost, Some(Modal::Lost(3))));
    assert!(!t.board().view.open && t.win.text().contains("Nouvel essai dans 3"));
    t.board().open(None);
    assert!(!t.board().view.open);
    let since = t.board().view.modal.as_ref().unwrap().1.since;
    t.update(|s| s.question = Some(Modal::Lost(2)));
    assert_eq!(t.board().view.modal.as_ref().unwrap().1.since, since, "le décompte ne rejoue pas l'entrée");
    t.click("[data-a=reessayer]");
    assert_eq!(t.asked(), [Command::Retry]);
    t.update(|s| (s.link, s.question) = (Link::Ok, None));
    assert!(t.board().view.modal.is_none() && t.win.text().contains("C’est reparti"));
    t.wait(5000.0);
    assert!(t.bare());
    // Un appui déjà parti quand la fenêtre arrive : rien ne repart avant une demi-seconde.
    let mut s = t.board().session.clone();
    (s.link, s.question) = (Link::Lost, Some(Modal::Lost(3)));
    t.ui.at(t.now);
    t.ui.set_session(s);
    t.click("[data-a=reessayer]");
    assert!(t.asked().is_empty() && t.board().view.modal.is_some());
    t.wait(600.0);
    t.click("[data-a=reessayer]");
    assert_eq!(t.asked(), [Command::Retry]);
}

/// Reprendre du début n'est qu'à l'hôte : un invité et un ami n'ont que la sortie, et elle a le foyer.
#[test]
fn une_coupure_chez_un_invite_n_a_que_la_sortie() {
    for role in [Who::Guest(Default::default()), Who::Friend] {
        let mut t = Try::new(Place::Tv, Session { role, ..session() });
        let mut s = t.board().session.clone();
        (s.link, s.question) = (Link::Lost, Some(Modal::Lost(0)));
        t.asked();
        t.ui.at(t.now);
        t.ui.set_session(s);
        t.wait(100.0);
        assert!(t.win.find(".ks-modal [data-a=part]") != crate::cristal::NONE && t.win.find("[data-a=reessayer]") == crate::cristal::NONE);
        assert_eq!(t.win.focused(), t.win.find(".ks-modal [data-a=part]"));
        // Un appui parti dans le jeu ne quitte pas ; le même, une demi-seconde plus tard, oui.
        t.key(Key::Enter);
        assert!(t.asked().is_empty() && t.board().view.modal.is_some(), "à 100 ms");
        t.wait(200.0);
        t.key(Key::Enter);
        assert!(matches!(t.asked()[..], [Command::Leave { .. }]));
    }
}

#[test]
fn un_reseau_lent_se_dit_une_fois_et_s_allege() {
    let mut t = Try::new(Place::Desk, session());
    t.update(|s| (s.link, s.image.now) = (Link::Weak, 24));
    assert!(t.win.text().contains("Le réseau ralentit") && t.win.text().contains("à 24"));
    t.click("[data-a=alleger]");
    assert_eq!(t.asked(), [Command::Lighten]);
    assert!(!t.win.text().contains("Le réseau ralentit"));
    // Il va et vient : pas un avis à chaque fois.
    t.update(|s| s.link = Link::Ok);
    t.update(|s| s.link = Link::Weak);
    assert!(!t.win.text().contains("Le réseau ralentit"));
    t.update(|s| s.link = Link::Ok);
    t.now += 610_000.0;
    t.update(|s| s.link = Link::Weak);
    assert!(t.win.text().contains("Le réseau ralentit"));
    let mut t = Try::new(Place::Desk, Session { role: crate::vues::session::Role::Friend, ..session() });
    t.update(|s| s.link = Link::Weak);
    assert!(!t.win.text().contains("Le réseau ralentit"), "un ami n'y peut rien");
}

#[test]
fn le_reseau_peine_apres_trois_secondes_sous_les_deux_tiers() {
    let (mut s, t) = (super::session::Slowing::default(), std::time::Instant::now());
    let at = |x: u64| t + std::time::Duration::from_millis(x);
    assert!(!s.see(None, at(0)) && !s.see(Some((24, 24)), at(0)));
    assert!(!s.see(Some((17, 24)), at(5000)) && !s.see(Some((17, 24)), at(9000)), "une petite baisse ne compte pas");
    assert!(!s.see(Some((12, 24)), at(10_000)) && !s.see(Some((12, 24)), at(12_900)));
    assert!(!s.see(Some((20, 24)), at(12_950)) && !s.see(Some((12, 24)), at(13_100)), "remonté entre-temps : on repart de zéro");
    assert!(!s.see(Some((12, 24)), at(16_000)) && s.see(Some((12, 24)), at(16_200)));
    assert!(s.see(Some((24, 24)), at(17_000)) && !s.see(Some((24, 24)), at(20_100)));
}

#[test]
fn une_demande_a_rejoindre_se_repond_sans_rien_ouvrir() {
    let mut t = Try::new(Place::Desk, session());
    t.update(|s| s.share.request = Some(("Nadia".into(), "iPhone".into())));
    let (x, y) = t.at("[data-a=accepte]");
    assert!(t.board().session.share.request.is_some() && t.ui.board.as_ref().unwrap().owns(&t.win, x, y));
    assert!(!t.ui.board.as_ref().unwrap().owns(&t.win, 600.0, 600.0), "le reste de l'image est à l'ordinateur");
    t.click("[data-a=accepte]");
    assert_eq!(t.asked(), [Command::Admit(true)]);
}

#[test]
fn un_invite_ne_voit_que_ce_qui_le_regarde() {
    let mut t = Try::new(Place::Desk, Session { role: Who::Guest(Right::Watch), recording: Some(134), ..session() });
    assert!(t.win.text().contains("02:14"), "l'enregistrement se voit, barre fermée");
    t.open();
    for q in ["[data-v=partage]", "[data-v=commandes]", "[data-v=micro]", "[data-v=cam]", "[data-a=stopEnreg]"] { assert_eq!(t.win.find(q), NONE, "{q}") }
    assert!(!t.board().shortcut('R') && !t.board().shortcut('m') && t.board().shortcut('S'));
    t.update(|s| s.role = Who::Guest(Right::Play));
    assert_ne!(t.win.find("[data-v=commandes]"), NONE);
}

#[test]
fn les_raccourcis_ne_passent_pas_par_la_barre() {
    let mut t = Try::new(Place::Desk, session());
    for k in ['v', 'm', 'r'] { assert!(t.board().shortcut(k)) }
    t.wait(100.0);
    assert_eq!(t.asked(), [Command::Mic(true), Command::Mouse(2), Command::Record(true)]);
    assert!(t.board().shortcut('/'));
    t.wait(300.0);
    assert!(t.win.text().contains("Tous les raccourcis"));
    t.key(Key::Escape);
    assert!(t.board().view.modal.is_none());
    t.board().session.image.codec = Codec::PyroWave;
    t.board().session.recording = None;
    t.board().shortcut('r');
    t.wait(100.0);
    assert!(t.asked().is_empty(), "PyroWave ne s'enregistre pas");
}

#[test]
fn le_bouton_flottant_se_glisse_et_se_range() {
    let mut t = Try::new(Place::Desk, Session { floating: true, ..session() });
    let (x, y) = t.at(".ks-bouton");
    t.send(Event::Move(x, y));
    t.send(Event::Down(x, y));
    t.send(Event::Move(900.0, 400.0));
    t.wait(200.0);
    t.send(Event::Up(900.0, 400.0));
    assert_eq!(t.board().view.open, false, "le lâcher n'est pas un clic");
    let Some(Command::ButtonAt(bx, by)) = t.asked().pop() else { panic!() };
    assert!(bx == 1.0 && by > 0.3 && by < 0.7);
    t.wait(800.0);
    t.click(".ks-bouton");
    assert!(t.board().view.open);
    let (col, b) = (t.win.rect(t.win.find(".ks-barre")).unwrap(), t.win.rect(t.win.find(".ks-bouton")).unwrap());
    assert!(col[0] + col[2] < b[0], "la colonne s'ouvre du côté libre");
    // La barre revient, panneau ouvert.
    t.click("[data-a=pan][data-v=commandes]");
    t.click("[data-v=\"menu:barre\"]");
    assert_eq!(t.asked(), [Command::FloatingMenu(false)]);
    assert!(t.board().view.pan == Some(Pan::Controls) && t.win.find(".ks-bouton") == NONE);
}

#[test]
fn une_fenetre_etroite_retire_les_etats_jamais_les_commandes() {
    let mut t = Try::sized(Place::Desk, (853.0, 533.0), session());
    t.open();
    assert!(t.board().view.tight >= 2);
    let r = t.win.rect(t.win.find(".ks-barre")).unwrap();
    assert!(r[0] >= -0.5 && r[0] + r[2] <= 853.5, "{r:?}");
    for p in Pan::ALL.iter().filter(|p| **p != Pan::Leave) { assert_ne!(t.win.find(&format!("[data-a=pan][data-v={}]", p.name())), NONE) }
}

#[test]
fn les_fonctions_a_venir_restent_cachees() {
    crate::vues::dispo::show_all(false);
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click("[data-a=pan][data-v=ordi]");
    assert_eq!(t.win.find("[data-a=sous]"), NONE);
    t.click("[data-a=ouvreOrdi]");
    assert_eq!(t.asked(), [Command::OpenComputer("deux".into())]);
    t.click("[data-a=pan][data-v=image]");
    assert_eq!(t.win.find("[data-v=agr]"), NONE);
    crate::vues::dispo::show_all(true);
    let mut t = Try::new(Place::Desk, session());
    t.open();
    t.click("[data-a=pan][data-v=ordi]");
    t.click("[data-a=sous][data-v=ecran]");
    assert_eq!(t.board().view.sub, Some(Sub::Display));
    t.click("[data-a=demandeEcran]");
    assert_eq!(t.asked(), [Command::AddDisplay("t".into())]);
    t.update(|s| if let Some(a) = &mut s.computer.added { a.1 = false });
    assert!(t.board().view.sub.is_none() && t.win.text().contains("Tablette est maintenant un écran"));
    crate::vues::dispo::show_all(false);
}

/// « Comme la fenêtre » : un bouton, une proposition qui s'efface ; deux, une question de dix secondes, qui n'écoute rien
/// la première demi-seconde.
#[test]
fn l_avis_de_la_fenetre() {
    let mut t = Try::new(Place::Desk, session());
    let words = |l: &[&str]| l.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    t.board().fit("", "Quelques secondes.", &words(&["Adapter l’écran"]));
    t.wait(20_000.0);
    assert!(!t.board().fitting() && t.asked().is_empty());
    t.board().fit("Adapter ?", "Un jeu est ouvert.", &words(&["Garder", "Adapter"]));
    t.wait(100.0);
    t.send(Event::Choose("[data-a=adapter]".into()));
    assert!(t.asked().is_empty() && t.board().fitting());
    t.wait(8_000.0);
    assert!(t.board().fitting());
    t.click("[data-a=garderTaille]");
    assert!(t.asked() == [Command::MatchWindow(false)] && !t.board().fitting());
    t.board().fit("Adapter ?", "Un jeu est ouvert.", &words(&["Garder", "Adapter"]));
    t.wait(12_000.0);
    assert!(t.asked().is_empty() && !t.board().fitting());
}

/// « Comme la fenêtre » ne se montre qu'à l'app qui sait suivre la sienne, et à la session qui le peut.
#[test]
fn comme_la_fenetre_se_montre_si_l_app_et_la_session_le_peuvent() {
    crate::vues::dispo::show_all(false);
    for (app, one) in [(false, true), (true, false), (true, true)] {
        crate::vues::dispo::window_follows(app);
        let mut s = session();
        s.image.follows = one;
        let mut t = Try::new(Place::Desk, s);
        t.board().panel(Pan::Image, true, None);
        t.wait(600.0);
        assert_eq!(t.win.find("[data-v=\"def:3\"]") != NONE, app && one, "{app} {one}");
        assert_eq!(t.win.find("[data-a=adapter]"), NONE);
    }
    crate::vues::dispo::window_follows(false);
}

#[test]
fn toujours_la_attend_une_reponse() {
    let mut t = Try::new(Place::Tv, session());
    t.update(|s| s.question = Some(Modal::Still(Still { minutes: 30, left: 90, of: 120, said: None })));
    assert!(t.win.text().contains("1:30") && t.focus().0 == "reste");
    t.key(Key::Escape);
    assert_eq!(t.asked(), [Command::Stay]);
}

#[test]
fn aucun_texte_ne_manque_ni_ne_garde_d_accolade() {
    crate::vues::dispo::show_all(true);
    let mut s = session();
    (s.away, s.relay, s.recording, s.pinned) = (true, true, Some(61), true);
    s.share.code = "305 718".into();
    s.share.guests = vec![Guest { name: "Nadia".into(), ..Guest::default() }, Guest::default()];
    s.image.changed = 2;
    for english in [false, true] {
        for place in [Place::Desk, Place::Tv, Place::Deck] {
            for role in [Who::Host, Who::Guest(Right::Both), Who::Friend] {
                let mut t = Try::new(place, Session { role, friend: "Sam".into(), left: "1 h".into(), ..s.clone() });
                crate::i18n::force_english(english);
                t.board().arrival(None);
                t.wait(100.0);
                let mut said = t.win.text();
                for p in Pan::ALL {
                    if p != Pan::Computer && p != Pan::Share || role == Who::Host { t.board().panel(p, true, None); t.wait(50.0); said += &t.win.text() }
                }
                t.board().close();
                for q in [Modal::Shortcuts, Modal::Lost(3), Modal::Elsewhere, Modal::Continued("Télé".into()), Modal::ConsoleStopped, Modal::Still(Still { minutes: 30, left: 90, of: 120, said: None })] {
                    t.board().view.modal = Some((q, Default::default()));
                    t.wait(50.0);
                    said += &t.win.text();
                }
                assert!(!said.contains(['{', '}', '‹', '@']), "{said}");
            }
        }
    }
    crate::i18n::force_english(false);
    crate::vues::dispo::show_all(false);
    assert!(crate::textes::missing().is_empty());
}

/// Ce que les écrans de la session demandent au moteur : un bas estompé, une rangée qui se replie, un verre aux coins ronds.
#[test]
fn le_moteur_estompe_replie_et_coupe() {
    use crate::cristal::{Exact, Html, Screen};
    let css = ".z{position:absolute;left:0;top:0;width:100px;height:100px;overflow:auto;-kn-estompe:40px}.z i{display:block;height:300px;background:#fff}.r{position:absolute;left:50%;top:150px;display:flex}.r p{margin:0}.v{position:absolute;left:20px;top:220px;width:60px;height:60px;border-radius:20px;backdrop-filter:blur(1px);clip-path:polygon(0 0,100% 0,100% 100%,0 100%)}.f{position:absolute;left:0;top:200px;width:200px;height:100px;background:#fff}";
    let mut w = Window::new(css, Screen { w: 200.0, h: 300.0, k: 1.0, reduced: false });
    w.exact = Exact::Always;
    let page = Html("<div class=\"z\"><i></i></div><div class=\"r\"><p>des mots et des mots et encore des mots</p></div><div class=\"f\"></div><div class=\"v\"></div>".into());
    w.draw(&page, 0.0);
    let alpha = |w: &Window, x: u32, y: u32| w.surface.pix.pixel(x, y).unwrap().alpha();
    assert_eq!((alpha(&w, 50, 50), alpha(&w, 50, 99) < 10), (255, true));
    // Tout en bas, plus rien ne s'estompe.
    let z = w.find(".z");
    w.scroll_to(z, (0.0, w.room(z)), None);
    w.draw(&page, 1.0);
    assert_eq!(alpha(&w, 50, 99), 255);
    let r = w.laid(w.find(".r")).unwrap();
    assert!(r[2] <= 100.0 && r[3] > 20.0, "{r:?}");
    // Le verre ne déborde pas de ses coins : le fond y reste le même.
    assert_eq!(w.surface.pix.pixel(21, 221).unwrap().red(), 255);
}

#[test]
fn toucher_le_haut_d_une_console_portable_ouvre_le_menu() {
    let mut t = Try::new(Place::Deck, session());
    t.send(Event::Down(800.0, 500.0));
    t.send(Event::Up(800.0, 500.0));
    assert!(!t.board().view.open);
    t.send(Event::Down(800.0, 20.0));
    t.send(Event::Up(800.0, 20.0));
    t.wait(300.0);
    assert!(t.board().view.open);
}

/// Un clic parti à l'ordinateur au bord haut (un onglet) : la barre attend que le pointeur le quitte.
#[test]
fn un_clic_au_bord_n_ouvre_pas_la_barre() {
    let mut t = Try::new(Place::Desk, session());
    t.send(Event::Move(640.0, 2.0));
    assert!(!t.ui.owns(&t.win, 640.0, 2.0), "le bord est à l'ordinateur");
    t.board().passed();
    t.wait(900.0);
    assert!(!t.board().is_open());
    t.send(Event::Move(640.0, 200.0));
    t.send(Event::Move(640.0, 2.0));
    t.wait(900.0);
    assert!(t.board().is_open() && t.ui.owns(&t.win, 640.0, 600.0));
}

/// Un avis à réponses ne prend que ses boutons ; la manette le reçoit quand le menu est demandé.
#[test]
fn un_avis_a_reponses_laisse_le_jeu_jouer() {
    use crate::vues::session::{Reply, Toast};
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place, session());
        t.wait(3000.0);
        assert!(!t.board().shown());
        let r = |v: &str| Reply { text: v.into(), act: "app", value: v.into(), main: v == "deux" };
        t.board().toast(Toast { icon: "stats", title: "Un avis".into(), text: "Son texte".into(), combo: None, replies: vec![r("un"), r("deux")], tone: Default::default(), place: "", motion: Default::default(), swap: None }, 8000.0);
        t.wait(400.0);
        assert!(t.board().shown() && !t.ui.holds_input() && !t.ui.owns(&t.win, 640.0, 500.0));
        let (x, y) = t.at("[data-v=deux]");
        assert!(t.ui.owns(&t.win, x, y));
        t.ui.toggle_menu();
        t.wait(9000.0);
        assert!(t.ui.holds_input() && t.win.find(".ks-avis") != NONE, "il attend la réponse");
        t.key(Key::Left);
        t.ui.orders.clear();
        t.key(Key::Enter);
        assert!(t.ui.orders.contains(&Order::Session(Command::Answer("un".into()))), "{place:?} : {:?}", t.ui.orders);
        assert!(!t.ui.holds_input());
        t.wait(1000.0);
        assert!(!t.board().shown());
    }
}

/// Fermé, les quatre touches se remplissent sans rien ouvrir : l'app s'en charge.
#[test]
fn la_combinaison_peut_etre_reconnue_par_l_app() {
    let mut t = Try::new(Place::Tv, session());
    t.board().outside = true;
    for i in 0..4 { t.board().combo(i, true) }
    t.wait(600.0);
    assert!(!t.ui.holds_input());
    for i in 0..4 { t.board().combo(i, false) }
    t.ui.toggle_menu();
    t.wait(300.0);
    for i in 0..4 { t.board().combo(i, true) }
    t.wait(600.0);
    assert!(!t.ui.holds_input(), "ouvert, elles le referment");
}

/// L'avis d'inactivité dit la phrase du cœur ; pour une session cachée, on ne peut que la garder.
#[test]
fn l_avis_du_coeur_garde_ses_mots() {
    use crate::vues::session::Said;
    let said = |away, left: &str| Said { title: "Bureau : vous êtes toujours là ?".into(), text: "Rien depuis 28 minutes.".into(), stay: "Rester".into(), left: left.into(), away };
    let mut t = Try::new(Place::Desk, session());
    t.update(|s| s.question = Some(Modal::Still(Still { minutes: 0, left: 75, of: 120, said: Some(said(true, "Il reste {time}")) })));
    assert!(t.win.text().contains("Bureau : vous êtes toujours là ?") && t.win.text().contains("Il reste 1:15") && !t.win.text().contains('{'), "{}", t.win.text());
    assert!(t.win.find("[data-a=part]") == NONE);
    t.update(|s| s.question = Some(Modal::Still(Still { minutes: 0, left: 0, of: 1, said: Some(said(false, "")) })));
    assert!(!t.win.text().contains("Il reste") && t.win.find("[data-a=part]") != NONE);
}

/// Un seul avis à la fois : le nouveau prend la place, et l'ancien s'en va pour de bon.
#[test]
fn un_avis_en_remplace_un_autre() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place, session());
        t.update(|s| s.link = Link::Weak);
        assert!(t.win.text().contains("Le réseau ralentit"));
        let now = t.now;
        t.board().at(now);
        t.board().say("fleche", "Souris des jeux".into());
        for _ in 0..100 { t.now += 16.0; t.ui.frame(&mut t.win, t.now); }
        assert!(t.win.text().contains("Souris des jeux") && !t.win.text().contains("Le réseau ralentit"), "{place:?} : {}", t.win.text());
    }
}

/// Un autre appareil a pris la main : la reprendre se choisit après l'avoir lu ; « Vous êtes toujours là ? » répond tout de suite.
#[test]
fn reprendre_la_main_attend_une_demi_seconde() {
    for place in [Place::Desk, Place::Deck, Place::Tv] {
        let mut t = Try::new(place, session());
        t.update(|s| s.question = Some(Modal::Elsewhere));
        t.key(Key::Enter);
        assert!(t.asked().is_empty() && t.board().view.modal.is_some(), "{place:?}");
        t.wait(600.0);
        t.key(Key::Enter);
        assert_eq!(t.asked(), [Command::TakeOver], "{place:?}");
    }
}

/// Un invité et un ami ne voient pas les réglages de l'hôte : voies du son, immersif, menu de session, presse-papiers.
#[test]
fn les_reglages_de_l_hote_ne_sont_qu_a_lui() {
    for (role, host) in [(Who::Host, true), (Who::Guest(Default::default()), false), (Who::Friend, false)] {
        let mut t = Try::new(Place::Desk, Session { role, ..session() });
        t.board().panel(Pan::Controls, true, None);
        t.wait(600.0);
        for k in ["immersiveMode", "sessionMenu", "sharedClipboard"] { assert_eq!(t.win.text().contains(tx(&format!("session.common.{k}"))), host, "{k} : {}", t.win.text()) }
        t.board().panel(Pan::Sound, true, None);
        t.wait(600.0);
        // Le panneau seul : la barre, elle, dit toujours ce qui s'entend.
        let all = t.win.text();
        let panel = all.rsplit(tx("session.panel.soundMicrophoneAndCamera")).next().unwrap();
        assert_eq!(panel.contains(tx("session.channels.stereo")), host, "{panel}");
    }
}
