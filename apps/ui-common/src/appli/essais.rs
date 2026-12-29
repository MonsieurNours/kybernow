//! Les gestes, joués sur de vrais écrans mis en page.

use super::*;
use crate::vues::SHEET;

fn entry(id: &str, rank: usize, favourite: bool) -> Entry {
    Entry { title: Title { id: id.into(), name: format!("Titre {id}"), source: "Steam".into(), favourite, when: "Hier".into(), initials: "T".into(), ..Title::default() }, source: "steam".into(), big: None, opened: rank == 0, rank }
}

fn world() -> World {
    let m = |id: &str, name: &str, on: bool| Machine {
        id: id.into(),
        name: name.into(),
        os: "Windows 11".into(),
        state: if on { State::Online } else { State::Offline },
        profile: Some(0),
        titles: Titles::Ready(vec![entry("a", 0, false), entry("b", 1, true), entry("c", 2, false), entry("d", 3, false)]),
        ..Machine::default()
    };
    World { machines: vec![m("un", "PC du salon", true), m("deux", "PC du grenier", false)], lists: vec!["Chez vous".into()], account: Some(("Camille".into(), "camille@exemple.org".into())), settings: vec![("computer", "image", "codec")], ..World::default() }
}

struct Try {
    ui: Ui,
    win: Window,
    now: f64,
}

impl Try {
    fn new(place: Place) -> Try {
        crate::i18n::force_english(false);
        let (w, h) = if place == Place::Desk { (1280.0, 800.0) } else { (1920.0, 1080.0) };
        let mut t = Try { ui: Ui::new(place, (w, h), world()), win: Window::new(SHEET, crate::cristal::Screen { w, h, k: 1.0, reduced: false }), now: 0.0 };
        t.wait(700.0);
        t.ui.frame(&mut t.win, t.now);
        t
    }
    fn wait(&mut self, ms: f64) {
        let end = self.now + ms;
        while self.now < end {
            self.now = (self.now + 50.0).min(end);
            self.ui.update(&mut self.win, self.now);
            self.ui.block.tick(self.now);
        }
    }
    fn send(&mut self, e: Event) {
        self.ui.event(e, &mut self.win, self.now);
        self.ui.update(&mut self.win, self.now);
    }
    fn key(&mut self, k: Key) {
        self.send(Event::Key { key: k, ctrl: false, shift: false, repeat: false });
        self.send(Event::KeyUp(k));
    }
    fn click(&mut self, q: &str) {
        self.ui.frame(&mut self.win, self.now);
        let n = self.win.find(q);
        assert_ne!(n, NONE, "absent : {q}");
        let r = self.win.rect(n).unwrap();
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        self.send(Event::Down(x, y));
        self.send(Event::Up(x, y));
    }
    fn orders(&mut self) -> Vec<Order> {
        self.ui.orders.drain(..).filter(|o| !matches!(o, Order::Sound(_))).collect()
    }
    fn there(&self, q: &str) -> bool {
        self.win.find(q) != NONE
    }
    fn focus(&self) -> String {
        let n = self.win.focused();
        if n == NONE { String::new() } else { let n = &self.win.dom.nodes[n]; n.attr("data-id").or(n.attr("data-a")).unwrap_or(&n.tag).to_string() }
    }
}

#[test]
fn la_plongee_d_un_bout_a_l_autre() {
    let mut t = Try::new(Place::Desk);
    t.click("[data-a=connecter]");
    assert_eq!(t.orders(), [Order::Connect { machine: "un".into(), title: None }]);
    assert!(t.there(".etapes") && t.focus() == "annuler");
    t.ui.stage(Step::Connecting);
    t.wait(300.0);
    t.ui.stage(Step::FirstImages);
    t.wait(300.0);
    assert!(t.win.dom.text_of(0).contains("Premières images"));
    assert_eq!(t.ui.mode, Mode::Connecting, "sans image, on n'entre pas");
    t.ui.block.set_picture(Some((16.0, 9.0)));
    t.ui.first_image();
    t.wait(1200.0);
    assert_eq!(t.ui.mode, Mode::Session);
    t.ui.frame(&mut t.win, t.now);
    // Rien au-dessus de l'image quand tout est fermé.
    assert!(t.win.surface.pix.data().iter().all(|v| *v == 0));
    t.ui.session_over();
    t.wait(1200.0);
    assert!(t.there(".fin") && t.focus() == "connecter");
}

#[test]
fn annuler_ramene_a_l_accueil() {
    let mut t = Try::new(Place::Desk);
    t.click("[data-a=connecter]");
    t.key(Key::Escape);
    assert_eq!(t.orders()[1], Order::Cancel);
    t.ui.first_image();
    t.wait(1500.0);
    assert_eq!(t.ui.mode, Mode::Home, "l'image arrivée trop tard n'ouvre rien");
}

#[test]
fn un_titre_attend_le_reveil() {
    let mut t = Try::new(Place::Desk);
    t.click(".l-autres [data-a=pc]");
    t.click(".l-tr [data-v=b]");
    assert_eq!(t.orders(), [Order::Shown { machine: "deux".into() }, Order::Wake { machine: "deux".into() }]);
    t.ui.answered(true);
    t.wait(500.0);
    assert!(t.orders().is_empty());
    t.wait(600.0);
    assert_eq!(t.orders(), [Order::Connect { machine: "deux".into(), title: Some("b".into()) }]);
}

#[test]
fn un_reveil_sans_reponse_dit_quoi_verifier() {
    let mut t = Try::new(Place::Tv);
    t.send(Event::Choose("[data-id=pc1]".into()));
    t.send(Event::Choose("[data-id=connect]".into()));
    assert_eq!(t.focus(), "stop");
    t.ui.answered(false);
    t.wait(100.0);
    assert!(t.there(".rv ul li") && t.focus() == "connect");
}

#[test]
fn menus_au_clavier() {
    let mut t = Try::new(Place::Desk);
    t.click("[data-a=menu]");
    assert_eq!(t.focus(), "autrecompte");
    t.key(Key::Down);
    assert_eq!(t.focus(), "gerercompte");
    t.key(Key::Escape);
    t.wait(300.0);
    assert!(!t.there(".sf") && t.focus() == "menu", "le foyer revient à la commande");
}

#[test]
fn la_recherche() {
    let mut t = Try::new(Place::Desk);
    t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
    t.send(Event::Text("grenier".into()));
    t.key(Key::Enter);
    assert!(t.orders().contains(&Order::Wake { machine: "deux".into() }));
    let mut t = Try::new(Place::Desk);
    t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
    t.send(Event::Text("format".into()));
    t.key(Key::Enter);
    assert!(t.orders().iter().any(|o| matches!(o, Order::Page { name: "ordinateur.reglage", value } if value == "un|image|codec")));
}

#[test]
fn la_telecommande() {
    let mut t = Try::new(Place::Tv);
    assert_eq!(t.focus(), "connect");
    t.key(Key::Down);
    t.key(Key::Down);
    assert_eq!(t.focus(), "ti-a");
    t.key(Key::Right);
    t.key(Key::Right);
    assert_eq!(t.focus(), "ti-c");
    t.key(Key::Down);
    assert!(t.focus().starts_with("pc") && t.there(".t-page.bas"));
    t.key(Key::Up);
    assert_eq!(t.focus(), "ti-c", "la rangée garde sa place");
    // Bref, OK ouvre ; maintenu, il met en favori.
    t.send(Event::Key { key: Key::Enter, ctrl: false, shift: false, repeat: false });
    t.wait(700.0);
    t.send(Event::KeyUp(Key::Enter));
    assert_eq!(t.orders(), [Order::Favourite { machine: "un".into(), title: "c".into(), on: true }]);
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Connect { machine: "un".into(), title: Some("c".into()) }]);
}

#[test]
fn une_demande_ne_s_accepte_pas_par_accident() {
    let mut t = Try::new(Place::Tv);
    t.ui.asked(Ask { display: false, computer: "un".into(), from: "portable".into() });
    t.wait(100.0);
    t.key(Key::Enter);
    assert!(t.orders().is_empty());
    t.wait(700.0);
    t.key(Key::Enter);
    assert_eq!(t.orders()[0], Order::Answer { accept: true, always: false });
    let mut t = Try::new(Place::Desk);
    t.ui.asked(Ask { display: false, computer: "un".into(), from: "portable".into() });
    t.wait(61_000.0);
    assert_eq!(t.orders(), [Order::Answer { accept: false, always: false }]);
}

#[test]
fn ce_qui_n_existe_pas_encore_ne_se_montre_pas() {
    let mut t = Try::new(Place::Tv);
    assert!(!t.there("[data-id=ecran]"));
    t = Try::new(Place::Desk);
    t.click("[data-a=plus]");
    assert!(t.there("[data-a=rejoindre]") && !t.there("[data-a=ecran]"));
}

#[test]
fn mouvement_reduit() {
    let mut t = Try::new(Place::Desk);
    t.ui.reduced = true;
    t.ui.block.set_reduced(true);
    t.win.resize(crate::cristal::Screen { w: 1280.0, h: 800.0, k: 1.0, reduced: true });
    t.click("[data-a=menu]");
    t.wait(150.0);
    t.ui.frame(&mut t.win, t.now);
    assert!(t.there(".sf") && !t.win.moving());
}

#[test]
fn les_textes_existent_dans_les_deux_langues() {
    for english in [false, true] {
        crate::i18n::force_english(english);
        crate::vues::dispo::show_all(true);
        for p in [Place::Desk, Place::Tv, Place::Deck] {
            let mut u = Ui::new(p, (1920.0, 1080.0), world());
            let _ = u.html();
            for k in [Kind::Account, Kind::Add, Kind::All, Kind::AsDisplay, Kind::Request] { let _ = u.layer(k); }
            u.search();
            let _ = u.search_layer();
        }
        crate::vues::dispo::show_all(false);
        assert_eq!(crate::textes::missing(), Vec::<String>::new());
    }
    crate::i18n::force_english(false);
}

/// À l'ouverture, le bloc de l'image du système, puis l'accueil ; un geste n'attend pas la fin du mouvement.
#[test]
fn l_ouverture_part_du_bloc_eteint_et_n_arrete_personne() {
    let mut b = Try::new(Place::Tv);
    b.ui.dawn();
    b.wait(100.0);
    assert!(b.there(".aube .lo-bl") && !b.there(".t-it"), "le bloc éteint, seul");
    b.ui.ready();
    b.wait(420.0);
    assert!(b.there(".t-it") && b.ui.veil().0 > 0.0);
    b.wait(400.0);
    assert_eq!(b.ui.veil(), (1.0, 0.0));
    let mut b = Try::new(Place::Tv);
    b.ui.dawn();
    b.ui.ready();
    b.wait(60.0);
    b.key(Key::Enter);
    b.wait(20.0);
    assert!(b.there("[data-id=connect]") || b.ui.mode == Mode::Connecting);
}

/// À la télé, un champ se remplit à la croix ; Retour ferme le clavier sans rien changer.
#[test]
fn un_champ_se_tape_a_la_croix() {
    use crate::vues::parcours::{Form, View};
    let mut b = Try::new(Place::Tv);
    b.ui.show_step(View::A5, Form::default(), false);
    b.wait(900.0);
    b.key(Key::Enter);
    b.wait(300.0);
    assert!(b.there(".sf.kb"), "OK sur le champ ouvre le clavier");
    b.send(Event::Choose("[data-id=\"k-1\"]".into()));
    b.send(Event::Choose("[data-id=k_eff]".into()));
    b.send(Event::Text("192.168.1.24".into()));
    b.send(Event::Choose("[data-id=k_ok]".into()));
    b.wait(300.0);
    assert!(!b.there(".sf.kb"));
    assert_eq!(b.ui.step_form().unwrap().address, "192.168.1.24");
    assert!(b.orders().iter().any(|o| matches!(o, Order::Typed("adr"))));
    b.key(Key::Enter);
    b.wait(100.0);
    b.send(Event::Text("9".into()));
    b.key(Key::Escape);
    b.wait(300.0);
    assert_eq!(b.ui.step_form().unwrap().address, "192.168.1.24");
}

/// Au repos, rien ne se redessine : ni l'interface, ni le bloc.
#[test]
fn l_accueil_au_repos_ne_bouge_pas() {
    for place in [Place::Desk, Place::Tv] {
        let mut b = Try::new(place);
        b.ui.dawn();
        b.ui.ready();
        b.wait(4000.0);
        let mut moved = Vec::new();
        for _ in 0..40 {
            b.now += 50.0;
            let cuts = b.ui.frame(&mut b.win, b.now);
            let f = b.ui.block.tick(b.now);
            if !cuts.is_empty() || f.moving || b.win.moving() || b.ui.veil().0 < 1.0 { moved.push((cuts.len(), f.moving, b.win.moving(), b.ui.veil().0, b.ui.next())) }
        }
        assert!(moved.is_empty(), "{place:?} {moved:?}");
    }
}

/// D'une page à l'autre de la bienvenue, puis à l'accueil : tout se lit, et le bloc entrouvert s'est rejoint.
#[test]
fn la_bienvenue_se_lit_jusqu_a_l_accueil() {
    use crate::vues::parcours::{Form, View};
    let lit = |b: &Try| { let p = &b.win.surface.pix; let (w, h) = (p.width(), p.height()); (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|(x, y)| p.pixel(*x, *y).unwrap().red() > 150).count() };
    for place in [Place::Tv, Place::Desk] {
        // Une machine lente saute des images : rien n'y change.
        for step in [50.0, 900.0] {
            let mut b = Try::new(place);
            b.ui.set_dark(true);
            let mut go = |b: &mut Try| for _ in 0..(3000.0_f64 / step).ceil().max(12.0) as usize { b.now += step; b.ui.frame(&mut b.win, b.now); b.ui.block.tick(b.now); };
            for v in [View::B1, View::B2, View::B3, View::B1] {
                b.ui.show_step(v, Form::default(), false);
                go(&mut b);
                assert!(lit(&b) > 5000, "{place:?} {v:?} à {step} ms : rien ne se lit");
                assert_eq!(b.ui.block.beam_and_opening().1 > 0.0, v == View::B1);
            }
            b.ui.leave_steps();
            go(&mut b);
            assert_eq!(b.ui.block.beam_and_opening().1, 0.0);
            assert!(lit(&b) > 5000, "{place:?} à {step} ms, {} points : l'accueil", lit(&b));
        }
    }
}

/// À la télé, le code du compte arrive sur la page déjà ouverte : ce qui était choisi le reste.
#[test]
fn le_choix_reste_quand_la_page_se_complete() {
    use crate::vues::parcours::{Form, View};
    let mut b = Try::new(Place::Tv);
    for v in [View::B1, View::B2] {
        b.ui.show_step(v, Form::default(), false);
        b.wait(1500.0);
        assert_eq!(b.focus(), "va", "{v:?}");
    }
    assert!(b.there("[data-a=va].vu"), "le bouton choisi se voit");
    let f = b.ui.step_form().unwrap();
    f.account_code = "8H3M34K7".into();
    b.wait(1500.0);
    assert_eq!(b.focus(), "va");
}
