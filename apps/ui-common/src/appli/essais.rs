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
    fn text(&mut self) -> String {
        self.ui.frame(&mut self.win, self.now);
        self.win.dom.nodes.iter().map(|n| n.text.as_str()).collect::<Vec<_>>().join(" ")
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
    assert!(t.ui.mode == Mode::Home && t.there("[data-a=connecter]") && t.focus() == "connecter", "droit à l'accueil");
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
    t.wait(600.0);
    t.click(".l-tr [data-v=b]");
    assert_eq!(t.orders(), [Order::Shown { machine: "deux".into() }, Order::Wake { machine: "deux".into() }]);
    t.ui.answered(true);
    t.wait(500.0);
    assert!(t.orders().is_empty());
    t.wait(600.0);
    assert_eq!(t.orders(), [Order::Reread { machine: "deux".into() }]);
    t.ui.reread("un", true);
    assert!(t.orders().is_empty(), "la réponse d'un autre");
    t.ui.reread("deux", true);
    assert_eq!(t.orders(), [Order::Connect { machine: "deux".into(), title: Some("b".into()) }]);
}

/// Prêté pendant qu'il se réveillait, ou déjà reparti : le titre ne s'ouvre pas, et rien ne le reprend.
#[test]
fn un_titre_ne_reprend_pas_un_ordinateur_prete_entre_temps() {
    for (lent, answers) in [(true, true), (false, false)] {
        for place in [Place::Desk, Place::Tv] {
            let mut t = Try::new(place);
            t.send(Event::Choose(if place == Place::Desk { ".l-autres [data-a=pc]" } else { "[data-id=\"pc:deux\"]" }.into()));
            t.wait(600.0);
            t.send(Event::Choose(if place == Place::Desk { ".l-tr [data-v=b]" } else { "[data-id=ti-b]" }.into()));
            t.ui.answered(true);
            t.wait(1100.0);
            assert!(t.orders().contains(&Order::Reread { machine: "deux".into() }), "{place:?}");
            if lent { let i = t.ui.world.machines.iter().position(|m| m.id == "deux").unwrap(); t.ui.world.machines[i].state = State::Lent("Prêté à Léo".into()) }
            t.ui.reread("deux", answers);
            t.wait(600.0);
            assert!(t.orders().is_empty() && t.ui.mode == Mode::Home, "{place:?}");
        }
    }
}

/// Rendu : sa rangée répond tout de suite, sous le message ; le second appui de « Reprendre » ne se connecte pas.
#[test]
fn rendu_les_titres_repondent_tout_de_suite() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        t.ui.world.machines[0].state = State::Lent("Prêté à Léo".into());
        t.wait(700.0);
        t.orders();
        let m = &mut t.ui.world.machines[0];
        (m.state, m.said) = (State::Online, Some(("L'ordinateur est à vous".into(), "Votre session est restée ouverte.".into())));
        t.wait(50.0);
        let text = t.win.text();
        assert!(text.contains("L'ordinateur est à vous") && text.contains("restée ouverte") && !text.contains(tx("link.titles.prete")), "{place:?} : {text}");
        t.send(Event::Choose(if place == Place::Desk { "[data-a=connecter]" } else { "[data-id=connect]" }.into()));
        assert!(t.orders().is_empty(), "{place:?}");
        // Au clavier, à la manette, à la télécommande : le titre se rejoint, puis s'ouvre.
        if place == Place::Tv { for _ in 0..3 { if !t.focus().starts_with("ti-") { t.key(Key::Down) } } } else { for _ in 0..40 { let n = t.win.focused(); if n != NONE && t.win.dom.nodes[n].attr("data-v") == Some("b") { break } t.key(Key::Tab) } }
        for _ in 0..3 { if place == Place::Tv && t.focus() != "ti-b" { t.key(Key::Right) } }
        t.key(Key::Enter);
        assert!(matches!(&t.orders()[..], [Order::Connect { title: Some(x), .. }] if x == "b"), "{place:?}");
    }
}

#[test]
fn un_reveil_sans_reponse_dit_quoi_verifier() {
    let mut t = Try::new(Place::Tv);
    t.send(Event::Choose("[data-id=\"pc:deux\"]".into()));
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
    // « Changer de compte » déconnecte aussitôt : il n'a jamais le foyer d'office.
    assert_eq!(t.focus(), "gerercompte");
    t.key(Key::Up);
    assert_eq!(t.focus(), "autrecompte");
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
    t.wait(600.0);
    assert!(t.orders().contains(&Order::Wake { machine: "deux".into() }));
    let mut t = Try::new(Place::Desk);
    t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
    t.send(Event::Text("format".into()));
    t.key(Key::Enter);
    t.wait(600.0);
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
    t.ui.asked(Ask { id: String::new(), display: false, computer: "un".into(), from: "portable".into(), stops: Vec::new(), told: None });
    t.wait(100.0);
    t.key(Key::Enter);
    assert!(t.orders().is_empty());
    t.wait(700.0);
    t.key(Key::Enter);
    assert_eq!(t.orders()[0], Order::Answer(String::new(), crate::near::Reply::Once));
    let mut t = Try::new(Place::Desk);
    t.ui.asked(Ask { id: String::new(), display: false, computer: "un".into(), from: "portable".into(), stops: Vec::new(), told: None });
    t.wait(61_000.0);
    assert_eq!(t.orders(), [Order::Answer(String::new(), crate::near::Reply::No)]);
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
    assert!(b.there("[data-id=connect]") && b.ui.mode == Mode::Home, "ce geste passe l'ouverture, sans rien lancer");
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
            let go = |b: &mut Try| for _ in 0..(3000.0_f64 / step).ceil().max(12.0) as usize { b.now += step; b.ui.frame(&mut b.win, b.now); b.ui.block.tick(b.now); };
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

/// La lumière passe dans l'étape en cours tant qu'elle dure, à la même heure partout ; même sur une machine trop lente pour le reste.
#[test]
fn la_lumiere_de_l_etape_en_cours_bouge() {
    for (place, lag) in [(Place::Desk, 0.0), (Place::Tv, 0.0), (Place::Tv, 90.0)] {
        let mut t = Try::new(place);
        t.win.lagging(lag);
        // De quoi se lasser du mouvement, avant la connexion.
        if lag > 0.0 { for k in [Key::Down, Key::Down, Key::Right, Key::Up, Key::Up] { t.key(k); for _ in 0..6 { t.now += 16.0; t.ui.frame(&mut t.win, t.now); } } }
        t.send(Event::Choose(if place == Place::Desk { "[data-a=connecter]" } else { "[data-id=connect]" }.into()));
        for _ in 0..90 { t.now += 16.0; t.ui.frame(&mut t.win, t.now); t.ui.block.tick(t.now); }
        assert_eq!(t.win.calm(), lag > 0.0, "{place:?} à {lag} ms");
        let r = t.win.all(".cx .la .cx-m", 0).first().and_then(|n| t.win.rect(*n)).expect("la marque de l'étape");
        let shot = |t: &mut Try| {
            let cuts = t.ui.frame(&mut t.win, t.now);
            assert!(t.win.moving(), "une autre image est attendue");
            let p = &t.win.surface.pix;
            let l: Vec<_> = (r[1] as u32 - 4..(r[1] + r[3]) as u32 + 4).flat_map(|y| (r[0] as u32 - 4..(r[0] + r[2]) as u32 + 4).map(move |x| (x, y))).map(|(x, y)| p.pixel(x, y).unwrap()).collect();
            (cuts.is_empty(), l)
        };
        let mut seen = Vec::new();
        for _ in 0..8 {
            t.now += 200.0;
            let (still, s) = shot(&mut t);
            assert!(!still, "{place:?} : rien n'est redessiné");
            seen.push(s);
        }
        // Elle est hors du trait une partie de la boucle.
        assert!(seen.windows(2).filter(|w| w[0] != w[1]).count() >= 3, "{place:?} : la lumière reste au même endroit");
    }
}

/// Un clic se relâche là où il a commencé ; un titre tenu devient un favori sans s'ouvrir.
#[test]
fn un_appui_et_son_relachement() {
    let middle = |t: &Try, q: &str| { let r = t.win.rect(t.win.find(q)).unwrap(); (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0) };
    let mut t = Try::new(Place::Desk);
    let (a, b) = (middle(&t, "[data-a=connecter]"), middle(&t, "[data-a=reglages]"));
    t.send(Event::Down(b.0, b.1));
    t.send(Event::Move(a.0, a.1));
    t.send(Event::Up(a.0, a.1));
    assert!(t.orders().is_empty() && t.ui.mode == Mode::Home, "un appui parti d'ailleurs ne connecte pas");
    t.send(Event::Up(a.0, a.1));
    assert!(t.orders().is_empty(), "un relâchement sans appui non plus");
    // Au doigt, sur un titre : bref il s'ouvre, tenu il devient un favori.
    let mut t = Try::new(Place::Tv);
    let p = middle(&t, "[data-id=ti-c]");
    t.send(Event::Down(p.0, p.1));
    t.wait(700.0);
    t.send(Event::Up(p.0, p.1));
    assert!(matches!(&t.orders()[..], [Order::Favourite { title, on: true, .. }] if title == "c"));
    assert_eq!(t.ui.mode, Mode::Home);
    t.wait(900.0);
    let p = middle(&t, "[data-id=ti-c]");
    t.send(Event::Down(p.0, p.1));
    t.wait(100.0);
    t.send(Event::Up(p.0, p.1));
    assert!(matches!(&t.orders()[..], [Order::Connect { title: Some(x), .. }] if x == "c"));
}

/// La liste change entre l'image et le geste : le geste ne va jamais à un autre ordinateur que celui qu'on voyait.
#[test]
fn se_connecter_ne_vise_que_l_ordinateur_montre() {
    let mut t = Try::new(Place::Desk);
    let mut w = world();
    w.machines.insert(0, Machine { id: "nouveau".into(), name: "Nouveau".into(), ..w.machines[1].clone() });
    t.ui.set_world(w.clone());
    assert_eq!(t.ui.machine().id, "un", "il garde sa place à l'écran, pas son rang");
    // Le deuxième de la liste d'avant, pas celle d'après.
    t.ui.event(Event::Choose("[data-a=pc]".into()), &mut t.win, t.now);
    assert_eq!(t.ui.machine().id, "deux");
    let mut t = Try::new(Place::Desk);
    w.machines.retain(|m| m.id != "un");
    t.ui.set_world(w);
    t.ui.event(Event::Choose("[data-a=connecter]".into()), &mut t.win, t.now);
    assert!(t.orders().is_empty() && t.ui.mode == Mode::Home, "il vient de partir : ce clic n'est pour personne");
    t.wait(100.0);
    assert!(!t.there("[data-a=connecter]") || t.ui.machine().id != "un");
}

/// Sans ordinateur ni compte, l'accueil ne dit rien de faux et propose le premier pas.
#[test]
fn un_accueil_sans_rien() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        t.ui.set_world(World::default());
        t.wait(300.0);
        let s = t.win.text();
        assert!(!s.contains(tx("link.home.states.online")) && s.contains(tx("link.start.emptyHome.findYourComputers")), "{s}");
        t.send(Event::Choose(if place == Place::Desk { ".l-act .pr" } else { "[data-id=connect]" }.into()));
        assert!(matches!(&t.orders()[..], [Order::Page { name: "ajouter", .. }]));
    }
    let mut t = Try::new(Place::Desk);
    t.ui.set_world(World { account: None, ..world() });
    t.wait(300.0);
    t.send(Event::Choose("[data-a=menu]".into()));
    assert!(matches!(&t.orders()[..], [Order::Page { name: "compte", .. }]) && !t.there(".sf.menu"), "pas de menu d'un compte qui n'existe pas");
}

/// Un identifiant peut contenir des deux-points : la recherche ouvre le bon titre, sur le bon ordinateur.
#[test]
fn la_recherche_avec_des_identifiants_a_deux_points() {
    let mut t = Try::new(Place::Desk);
    let mut w = world();
    w.machines[1].id = "aa:bb:%3A".into();
    w.machines[1].state = State::Online;
    if let Titles::Ready(l) = &mut w.machines[1].titles { l[2] = Entry { title: Title { id: "steam:42".into(), name: "Phare".into(), ..l[2].title.clone() }, ..l[2].clone() } }
    t.ui.set_world(w);
    t.wait(100.0);
    t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
    t.send(Event::Text("phare".into()));
    t.key(Key::Enter);
    t.wait(600.0);
    assert!(t.orders().iter().any(|o| matches!(o, Order::Connect { machine, title: Some(x) } if machine == "aa:bb:%3A" && x == "steam:42")));
}

/// Au doigt : glisser fait défiler sans rien choisir, toucher choisit, tenir un titre le met en favori.
#[test]
fn le_doigt_defile_touche_et_tient() {
    let mut t = Try::new(Place::Desk);
    let mut w = world();
    if let Titles::Ready(l) = &mut w.machines[0].titles { *l = (0..60).map(|i| entry(&format!("t{i}"), i, false)).collect() }
    t.ui.set_world(w);
    t.wait(100.0);
    t.click("[data-a=tout]");
    t.wait(600.0);
    t.ui.frame(&mut t.win, t.now);
    let at = |t: &Try| t.win.rect(t.win.find(".tout [data-v=t9]")).unwrap();
    let r = at(&t);
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    t.send(Event::Finger(Touch::Down, x, y));
    t.send(Event::Finger(Touch::Move, x, y - 5.0));
    for i in 1..12 { t.send(Event::Finger(Touch::Move, x, y - 10.0 * i as f32)); t.wait(16.0); }
    t.wait(700.0);
    t.send(Event::Finger(Touch::Up, x, y - 110.0));
    t.wait(400.0);
    t.ui.frame(&mut t.win, t.now);
    assert!(at(&t)[1] < r[1] - 60.0, "la grille a suivi le doigt : {} puis {}", r[1], at(&t)[1]);
    assert!(t.orders().is_empty(), "ni titre ouvert, ni favori");
    let r = at(&t);
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    t.send(Event::Finger(Touch::Down, x, y));
    t.wait(700.0);
    t.send(Event::Finger(Touch::Up, x, y));
    assert!(matches!(&t.orders()[..], [Order::Favourite { title, on: true, .. }] if title == "t9"));
    // Le favori est passé devant ; un autre, encore à l'écran, une fois la liste posée.
    t.wait(600.0);
    t.ui.frame(&mut t.win, t.now);
    let r = t.win.rect(t.win.find(".tout [data-v=t12]")).unwrap();
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    t.send(Event::Finger(Touch::Down, x, y));
    t.send(Event::Finger(Touch::Up, x + 3.0, y));
    assert!(matches!(&t.orders()[..], [Order::Connect { title: Some(x), .. }] if x == "t12"));
}

/// La recherche ne connecte que ce qui se connecte : un voisin ouvre la page d'ajout, le reste se montre.
#[test]
fn la_recherche_n_ouvre_pas_de_session_vers_un_voisin() {
    use crate::vues::accueil::Command;
    let mut w = world();
    let main = |act: &str| Command { act: act.to_string().leak(), label: "Agir".into(), main: true, ..Command::default() };
    w.machines.push(Machine { id: "trouve:x@192.0.2.1:9443".into(), name: "Voisin".into(), door: true, ..Machine::default() });
    w.machines.push(Machine { id: "emprunt".into(), name: "Chez Zoe".into(), commands: vec![main("emprunter")], ..Machine::default() });
    w.machines.push(Machine { id: "ps:1".into(), name: "Stele".into(), console: true, commands: vec![main("jouer")], ..Machine::default() });
    for (q, shown) in [("voisin", None), ("zoe", Some("emprunt")), ("stele", Some("ps:1")), ("salon", Some("un"))] {
        let mut t = Try::new(Place::Desk);
        t.ui.set_world(w.clone());
        t.wait(100.0);
        t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
        t.send(Event::Text(q.into()));
        t.key(Key::Enter);
        t.wait(600.0);
        let o = t.orders();
        assert_eq!(o.iter().any(|o| matches!(o, Order::Connect { .. })), q == "salon", "{q} : {o:?}");
        assert_eq!(o.iter().any(|o| matches!(o, Order::Command { machine, act } if machine == "emprunt" && act == "emprunter")), q == "zoe", "{q} : {o:?}");
        match shown { None => assert!(o.iter().any(|o| matches!(o, Order::Page { name: "ajouter", .. })) && t.ui.machine().id == "un"), Some(id) => assert_eq!(t.ui.machine().id, id) }
    }
}

/// L'ordinateur d'un ami se trouve par son propriétaire ou par la machine, et fait ce que fait sa tuile.
#[test]
fn la_recherche_emprunte_l_ordinateur_d_un_ami() {
    use crate::vues::accueil::Command;
    for (off, q) in [(false, "camille"), (false, "tour-bl"), (true, "camille")] {
        let mut w = world();
        w.machines.push(Machine { id: "ami".into(), name: "Ordinateur de Camille".into(), os: "TOUR-BLEUE".into(), state: State::Known("Libre".into()), commands: vec![Command { act: "emprunter", label: "Emprunter".into(), main: true, off, ..Command::default() }], ..Machine::default() });
        let mut t = Try::new(Place::Desk);
        t.ui.set_world(w);
        t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
        t.send(Event::Text(q.into()));
        t.wait(600.0);
        assert_eq!(t.win.dom.text_of(t.win.find(".pal .po-v")).contains("Emprunter"), !off, "{q}");
        t.key(Key::Enter);
        assert_eq!(t.orders().iter().any(|o| matches!(o, Order::Command { machine, act } if machine == "ami" && act == "emprunter")), !off, "{q}");
        assert_eq!(t.ui.machine().id, "ami", "pas libre : il se montre");
    }
}

/// Prêté, il se montre ; un clic ne le reprend pas, et ne s'y connecte pas.
#[test]
fn la_recherche_montre_un_ordinateur_prete() {
    let mut t = Try::new(Place::Desk);
    t.ui.world.machines[1].state = State::Lent("Prêté à Léo".into());
    t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
    t.send(Event::Text("grenier".into()));
    t.wait(600.0);
    t.key(Key::Enter);
    assert!(!t.orders().iter().any(|o| matches!(o, Order::Connect { .. } | Order::Wake { .. } | Order::TakeBack { .. })) && t.ui.machine().id == "deux");
}

/// Une demi-seconde sans appui : Entrée attend, puis ouvre la ligne choisie ; d'autres lettres ou un clic l'annulent.
#[test]
fn la_recherche_attend_une_demi_seconde() {
    let open = |q: &str| {
        let mut t = Try::new(Place::Desk);
        t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
        t.send(Event::Text(q.into()));
        t
    };
    let went = |t: &mut Try| t.orders().iter().any(|o| matches!(o, Order::Wake { .. } | Order::Connect { .. }));
    let mut t = open("grenier");
    t.key(Key::Enter);
    t.wait(300.0);
    assert!(!went(&mut t) && t.there(".pal"));
    // Un état change ailleurs : la même ligne est choisie, elle s'ouvre quand même.
    let mut w = t.ui.world.clone();
    w.machines[0].display = "Autre chose".into();
    t.ui.set_world(w);
    t.wait(600.0);
    assert!(went(&mut t) && !t.ui.is_open(Kind::Search));
    // D'autres lettres : l'appui d'avant ne vaut plus.
    let mut t = open("greni");
    t.key(Key::Enter);
    t.send(Event::Text("er".into()));
    t.wait(1200.0);
    assert!(!went(&mut t) && t.there(".pal"));
    // Un double appui n'ouvre pas ce qui vient de se poser.
    let mut t = open("grenier");
    t.click(".pal [role=option]");
    assert!(!went(&mut t) && t.there(".pal"));
    t.wait(600.0);
    t.click(".pal [role=option]");
    assert!(went(&mut t));
    // Rien de tapé : le raccourci, puis Entrée aussitôt.
    let mut t = open("");
    t.key(Key::Enter);
    t.wait(1200.0);
    assert!(!went(&mut t) && t.there(".pal"));
}

/// « Emprunter » devient « Demander à… » sous la main : la demande ne part pas chez l'ami, ni par Entrée, ni d'un clic.
#[test]
fn la_recherche_repart_quand_le_verbe_change() {
    use crate::vues::accueil::Command;
    let world_with = |label: &str| {
        let mut w = world();
        w.machines.push(Machine { id: "ami".into(), name: "Ordinateur de Camille".into(), state: State::Known("Libre".into()), commands: vec![Command { act: "emprunter", label: label.into(), main: true, ..Command::default() }], ..Machine::default() });
        w
    };
    let open = || {
        let mut t = Try::new(Place::Desk);
        t.ui.set_world(world_with("Emprunter"));
        t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
        t.send(Event::Text("camille".into()));
        t
    };
    let went = |t: &mut Try| t.orders().iter().any(|o| matches!(o, Order::Command { .. }));
    let mut t = open();
    t.key(Key::Enter);
    t.wait(200.0);
    t.ui.set_world(world_with("Demander à Camille"));
    t.wait(1500.0);
    assert!(!went(&mut t) && t.there(".pal"), "l'Entrée valait pour « Emprunter »");
    t.key(Key::Enter);
    assert!(went(&mut t), "lue, elle vaut pour « Demander »");
    // Au clic.
    let mut t = open();
    t.wait(600.0);
    t.ui.set_world(world_with("Demander à Camille"));
    t.wait(100.0);
    t.click(".pal [role=option]");
    assert!(!went(&mut t) && t.there(".pal"));
    t.wait(500.0);
    t.click(".pal [role=option]");
    assert!(went(&mut t));
    // Des états qui changent sans toucher à la liste ne repoussent pas l'attente.
    let mut t = open();
    t.key(Key::Enter);
    for i in 0..5 {
        t.wait(90.0);
        let mut w = world_with("Emprunter");
        w.machines[0].display = format!("Image {i}");
        t.ui.set_world(w);
    }
    assert!(!went(&mut t));
    t.wait(100.0);
    assert!(went(&mut t), "une demi-seconde en tout");
}

/// Plusieurs comptes sur l'appareil : le menu les montre tous, et chaque commande dit lequel.
#[test]
fn le_menu_montre_tous_les_comptes() {
    let mut t = Try::new(Place::Desk);
    t.ui.set_world(World { more_accounts: vec![("Atelier".into(), "relais.exemple.org".into())], ..world() });
    t.wait(100.0);
    for (q, o) in [("[data-a=deconnecter][data-v=\"1\"]", Order::SignOut(1)), ("[data-a=autrecompte][data-v=\"1\"]", Order::Page { name: "compte", value: "1".into() }), ("[data-a=gerercompte][data-v=\"0\"]", Order::Page { name: "reglages.comptes", value: "0".into() })] {
        t.click("[data-a=menu]");
        t.wait(400.0);
        assert!(t.win.text().contains("Atelier") && t.win.text().contains("Camille"));
        t.click(q);
        assert_eq!(t.orders(), [o]);
        t.wait(400.0);
    }
}

/// À la télé, le bloc refermé se tourne de nouveau vers le bouton choisi.
#[test]
fn le_bloc_referme_retrouve_son_bouton() {
    let mut t = Try::new(Place::Tv);
    let pose = |t: &mut Try| {
        let mut l = [0.0; 2];
        for _ in 0..400 { t.now += 16.0; t.ui.frame(&mut t.win, t.now); let f = t.ui.block.tick(t.now); l = [f.n[12], f.n[13]] }
        let p = t.ui.block.place();
        [p.x as f32, p.y as f32, p.side as f32, l[0], l[1]].map(|v| (v * 20.0).round() / 20.0)
    };
    let before = pose(&mut t);
    t.send(Event::Choose("[data-id=connect]".into()));
    t.wait(1500.0);
    t.ui.block.set_picture(Some((16.0, 9.0)));
    t.ui.first_image();
    pose(&mut t);
    assert_eq!(t.ui.mode, Mode::Session);
    t.ui.session_over();
    let after = pose(&mut t);
    assert_eq!(t.ui.mode, Mode::Home);
    assert_eq!(before[3..], after[3..]);
    assert_eq!((before[2], after[2]), (457.6, 440.0), "revenu à sa place, il n'avance qu'au prochain choix");
}

/// Un nom que l'appareil ne sait pas écrire du tout ne laisse pas un vide.
#[test]
fn un_nom_impossible_a_lire_en_prend_un_autre() {
    let mut t = Try::new(Place::Desk);
    let mut w = world();
    // Rien que des signes sans dessin.
    w.machines[0].name = "\u{FE0F}\u{200D}".into();
    if let Titles::Ready(l) = &mut w.machines[0].titles { l[1].title.name = "\u{200B}".into() }
    t.ui.set_world(w);
    t.wait(200.0);
    let s = t.win.text();
    assert!(s.contains("Ordinateur 1"), "{s}");
    assert_eq!(t.ui.machine().entries()[1].title.name, "Jeu 2");
}

/// Sur console portable et à la télé, la rangée suit le doigt jusqu'à « Tout voir », et la page montre les autres
/// ordinateurs ; rien n'est choisi en chemin.
#[test]
fn la_rangee_de_l_accueil_suit_le_doigt() {
    let run = |t: &mut Try, ms: f64| for _ in 0..(ms / 16.0) as usize { t.now += 16.0; t.ui.frame(&mut t.win, t.now); };
    for place in [Place::Deck, Place::Tv] {
        let mut t = Try::new(place);
        let mut w = world();
        if let Titles::Ready(l) = &mut w.machines[0].titles { *l = (0..30).map(|i| entry(&format!("t{i}"), i, false)).collect() }
        t.ui.set_world(w);
        run(&mut t, 600.0);
        let end = |t: &mut Try| { t.ui.frame(&mut t.win, t.now); t.win.rect(t.win.find("[data-id=tout]")).unwrap() };
        let from = end(&mut t);
        assert!(from[0] > t.ui.size.0 - 100.0, "{place:?} : hors de l'écran au départ");
        let y = from[1] + from[3] / 2.0;
        let swipe = |t: &mut Try, a: (f32, f32), b: (f32, f32)| {
            t.send(Event::Finger(Touch::Down, a.0, a.1));
            for i in 1..=12 { let v = i as f32 / 12.0; t.send(Event::Finger(Touch::Move, a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v)); run(t, 16.0) }
            t.send(Event::Finger(Touch::Up, b.0, b.1));
            run(t, 900.0);
        };
        swipe(&mut t, (900.0, y), (700.0, y));
        let r = end(&mut t);
        assert!(r[0] < from[0] - 180.0, "{place:?} : {} puis {}", from[0], r[0]);
        for _ in 0..5 { swipe(&mut t, (1200.0, y), (300.0, y)) }
        let r = end(&mut t);
        assert!(r[0] + r[2] <= t.ui.size.0 && r[0] + r[2] > t.ui.size.0 - 200.0, "{place:?} : « Tout voir » au bout, {r:?}");
        assert!(t.orders().is_empty(), "rien n'est choisi");
        swipe(&mut t, (900.0, 900.0), (900.0, 700.0));
        t.ui.frame(&mut t.win, t.now);
        assert!(t.win.rect(t.win.find("[data-id=\"pc:deux\"]")).unwrap()[1] < 800.0, "{place:?} : les autres ordinateurs");
        let r = end(&mut t);
        t.send(Event::Finger(Touch::Down, r[0] + 20.0, r[1] + 20.0));
        t.send(Event::Finger(Touch::Up, r[0] + 20.0, r[1] + 20.0));
        run(&mut t, 400.0);
        assert!(t.there(".tout"), "{place:?} : « Tout voir » se touche");
    }
}

/// Trois cents titres arrivent par morceaux, tous, en quelques images ; une recherche repart du début.
#[test]
fn tout_voir_arrive_par_morceaux() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        let mut w = world();
        if let Titles::Ready(l) = &mut w.machines[0].titles { *l = (0..300).map(|i| entry(&format!("t{i}"), i, false)).collect() }
        t.ui.set_world(w);
        t.wait(100.0);
        t.send(Event::Choose(if place == Place::Desk { "[data-a=tout]" } else { "[data-id=tout]" }.into()));
        let count = |t: &Try| t.win.all(".tout .tu,.tout .tt", 0).len();
        assert!((40..100).contains(&count(&t)), "{place:?} : {}", count(&t));
        assert_eq!(t.ui.next(), 0.0, "la suite n'attend pas un geste");
        for _ in 0..6 { t.now += 16.0; t.ui.update(&mut t.win, t.now) }
        assert_eq!(count(&t), 300, "{place:?}");
    }
}

/// Tout ce qui se choisit à l'accueil tient dans l'écran, avec « Prêter » et sans jeux, sur chaque appareil, dans les deux
/// langues ; et rien n'annonce d'autres ordinateurs quand il n'y en a pas.
#[test]
fn l_accueil_tient_dans_l_ecran() {
    use crate::vues::accueil::Command;
    for (place, size) in [(Place::Deck, (1728.0, 1080.0)), (Place::Tv, (1920.0, 1080.0))] {
        for english in [false, true] {
            crate::i18n::force_english(english);
            for titles in [false, true] {
                let mut w = world();
                w.machines.truncate(1);
                (w.console, w.card, w.account) = (None, true, None);
                let m = &mut w.machines[0];
                if !titles { m.titles = Titles::Hidden }
                m.keeps_profiles = true;
                m.commands = vec![Command { act: "connecter", label: tx("link.tv.home.connect").into(), main: true, ..Command::default() }, Command { act: "preter", label: tx("settings.pret.preter").into(), ..Command::default() }, Command { act: "computer", label: tx("link.tv.home.computer").into(), ..Command::default() }];
                let mut t = Try::new(place);
                crate::i18n::force_english(english);
                t.ui = Ui::new(place, size, w);
                t.win = Window::new(SHEET, crate::cristal::Screen { w: size.0, h: size.1, k: 1.0, reduced: false });
                t.wait(600.0);
                for n in t.win.all(".t-act .t-it,.t-prof .t-it,.q-ban,.q-ban .t-it,.t-haut .t-it", 0) {
                    let r = t.win.rect(n).unwrap();
                    assert!(r[0] >= 40.0 && r[0] + r[2] <= size.0 - 40.0, "{place:?}, anglais {english}, titres {titles} : « {} » {r:?}", t.win.dom.text_of(n));
                }
                assert!(!t.there(".t-autres"), "aucun autre ordinateur");
            }
        }
    }
    crate::i18n::force_english(false);
}

/// Un invité voit les titres d'un ordinateur sans pouvoir les ouvrir : la phrase le dit, et rien n'y invite.
#[test]
fn des_titres_a_regarder_seulement() {
    let say = "Sam vous montre ses jeux et ses apps.";
    for (place, on) in [(Place::Desk, true), (Place::Desk, false), (Place::Tv, true), (Place::Tv, false), (Place::Deck, true)] {
        let mut t = Try::new(place);
        let mut w = world();
        let m = &mut w.machines[0];
        (m.looks, m.state) = (Some(say.into()), if on { State::Online } else { State::Offline });
        t.ui.set_world(w);
        t.wait(600.0);
        let s = t.win.text();
        assert!(s.contains(say) && s.contains(tx("link.titles.mixte")), "{place:?} : {s}");
        for no in ["link.titles.eteint", "link.titles.reprendre"] { assert!(!s.contains(tx(no)), "{place:?}, allumé {on}, « {} » : {s}", tx(no)) }
        assert!(!t.there("[data-a=titre]") && !t.there(".fv-t,.fv-m"), "{place:?}");
        t.orders();
        if place != Place::Desk {
            t.send(Event::Choose("[data-id=ti-c]".into()));
            t.key(Key::Enter);
        }
        t.wait(900.0);
        assert!(!t.orders().iter().any(|o| matches!(o, Order::Connect { .. } | Order::Favourite { .. } | Order::Wake { .. })) && t.ui.mode == Mode::Home, "{place:?} : rien ne s'ouvre");
        if place == Place::Desk {
            t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
            t.send(Event::Text("titre c".into()));
            t.wait(200.0);
            let shut: Vec<String> = t.win.all(".pal [role=option][aria-disabled]", 0).iter().map(|n| t.win.dom.text_of(*n)).collect();
            assert!(shut.iter().any(|l| l.contains("Titre c") && l.contains(say)) && !shut.iter().any(|l| l.contains(tx("link.titles.search.lancer"))), "elle les montre, avec leur raison : {shut:?}");
            t.orders();
            t.wait(600.0);
            t.click(".pal [role=option][aria-disabled]");
            assert!(t.orders().is_empty() && t.there(".pal"), "rien ne s'ouvre");
        }
    }
}

/// « Ajouter » avec plus d'ordinateurs que l'écran n'en montre : la liste défile, à la molette, au doigt et au foyer ;
/// le titre et le pied restent.
#[test]
fn la_liste_d_ajout_defile() {
    use crate::vues::parcours::{Form, View};
    for place in [Place::Desk, Place::Deck, Place::Tv] {
        let mut t = Try::new(place);
        // Une console portable a l'image d'une télé, moins haute.
        if place == Place::Deck {
            t.win = Window::new(SHEET, crate::cristal::Screen { w: 1280.0, h: 800.0, k: 1280.0 / 1728.0, reduced: false });
            t.ui.resize((1728.0, 1080.0), 1280.0 / 1728.0);
        }
        let near = |i: usize| crate::vues::accueil::Computer { id: format!("v{i}"), name: format!("Voisin {i}"), ..Default::default() };
        let form = |n: usize| Form { found: (0..n).map(near).collect(), consoles: true, friends: true, ..Form::default() };
        t.ui.show_step(View::A1, form(9), false);
        t.wait(1200.0);
        t.ui.frame(&mut t.win, t.now);
        let screen = t.win.screen();
        let zone = t.win.find(".q-corps");
        let r = t.win.rect(zone).unwrap();
        let inside = |t: &Try, q: &str| { let b = t.win.rect(t.win.find(q)).unwrap(); b[1] >= r[1] - 1.0 && b[1] + b[3] <= r[1] + r[3] + 1.0 };
        assert!(r[1] > 0.0 && r[1] + r[3] <= screen.h / screen.k, "{place:?} : la liste tient dans l'écran, {r:?}");
        assert!(t.win.rect(t.win.find("h1")).unwrap()[1] > 0.0, "{place:?} : le titre reste");
        assert!(inside(&t, "[data-v=v0]") && !inside(&t, "[data-v=v8]"), "{place:?}");
        let (x, y) = ((r[0] + r[2] / 2.0) * screen.k, (r[1] + r[3] / 2.0) * screen.k);
        // La molette, jusqu'en bas, et retour.
        t.send(Event::Wheel { x, y, dx: 0.0, dy: 5000.0 });
        t.wait(600.0);
        t.ui.frame(&mut t.win, t.now);
        assert!(!inside(&t, "[data-v=v0]") && inside(&t, "[data-a=adresse]"), "{place:?} : tout se voit en bas");
        t.send(Event::Wheel { x, y, dx: 0.0, dy: -5000.0 });
        t.wait(600.0);
        // Le doigt : la liste suit, et rien n'est choisi.
        t.orders();
        for (k, dy) in [(Touch::Down, 0.0), (Touch::Move, -40.0), (Touch::Move, -160.0), (Touch::Up, -160.0)] { t.send(Event::Finger(k, x, y + dy)) }
        t.wait(900.0);
        t.ui.frame(&mut t.win, t.now);
        assert!(!inside(&t, "[data-v=v0]") && t.orders().is_empty(), "{place:?} : au doigt");
        t.send(Event::Wheel { x, y, dx: 0.0, dy: -5000.0 });
        t.wait(600.0);
        // Le foyer, à la manette : chaque ordinateur qu'il prend est entier à l'écran.
        t.win.set_focus(t.win.find("[data-v=v0]"), true);
        if place != Place::Desk {
            for i in 1..9 {
                t.key(Key::Down);
                t.wait(500.0);
                t.ui.frame(&mut t.win, t.now);
                let q = format!("[data-v=v{i}]");
                assert!(t.win.focused() == t.win.find(&q) && inside(&t, &q), "{place:?} : le foyer sur {q}");
            }
        } else {
            for _ in 0..8 { t.key(Key::Tab) }
            t.wait(500.0);
            t.ui.frame(&mut t.win, t.now);
            assert!(t.win.focused() == t.win.find("[data-v=v8]") && inside(&t, "[data-v=v8]"), "le clavier");
        }
        // Peu d'ordinateurs : rien ne défile.
        t.ui.show_step(View::A2, form(0), false);
        t.wait(900.0);
        t.ui.show_step(View::A1, form(1), true);
        t.wait(1200.0);
        t.ui.frame(&mut t.win, t.now);
        t.send(Event::Wheel { x, y, dx: 0.0, dy: 5000.0 });
        t.wait(400.0);
        assert_eq!(t.win.scrolled(t.win.find(".q-corps")), (0.0, 0.0), "{place:?}");
    }
}

/// L'accueil d'une télé, à la télécommande : aller et retour, avec et sans titres, un et plusieurs ordinateurs, un bandeau, un
/// problème. Le foyer est toujours entier, « Se connecter » revient, et la page redescend quand on quitte les autres
/// ordinateurs.
#[test]
fn l_accueil_se_parcourt_aller_et_retour() {
    let shelves = || vec![Titles::Hidden, Titles::Empty, Titles::Reading, Titles::Ready(vec![entry("a", 0, false)]), Titles::Ready((0..14).map(|i| entry(&format!("t{i}"), i, i % 3 == 1)).collect())];
    for place in [Place::Tv, Place::Deck] {
        for os in [false, true] {
            for (i, titles) in shelves().into_iter().enumerate() {
                for (many, extra) in [(1, i % 2 == 0), (2, i % 2 == 1), (9, true), (9, false)] {
                    if os && (place == Place::Deck || many == 2) { continue }
                    let what = format!("{place:?}, Link OS {os}, titres {i}, {many} ordinateurs, bandeau {extra}");
                    let mut t = Try::new(place);
                    if place == Place::Deck {
                        t.win = Window::new(SHEET, crate::cristal::Screen { w: 1280.0, h: 800.0, k: 1280.0 / 1728.0, reduced: false });
                        t.ui.resize((1728.0, 1080.0), 1280.0 / 1728.0);
                    }
                    t.ui.os = os;
                    let mut w = world();
                    let model = w.machines[0].clone();
                    w.machines = (0..many).map(|k| Machine { id: format!("m{k}"), name: format!("PC numéro {k}"), titles: titles.clone(), ..model.clone() }).collect();
                    if extra {
                        w.machines[0].banner = Some(Banner { kind: "dispo", title: "Une version est disponible".into(), text: "Une minute environ.".into(), acts: vec![Command { act: "majstation", label: "Mettre à jour".into(), icon: "", main: true, off: false }, Command { act: "plustard", label: "Plus tard".into(), icon: "", main: false, off: false }] });
                        w.console = Some(("PS5".into(), "En veille".into(), None));
                    }
                    t.ui.set_world(w);
                    t.ui.frame(&mut t.win, t.now);
                    t.wait(700.0);
                    t.ui.frame(&mut t.win, t.now);
                    let mut trail = String::new();
                    let mut go = |t: &mut Try, k: Key| {
                        let from = t.focus();
                        // L'app peint chaque image : un mouvement part de la première.
                        t.key(k);
                        t.ui.frame(&mut t.win, t.now);
                        t.wait(500.0);
                        t.ui.frame(&mut t.win, t.now);
                        trail += &format!(" {k:?}:{}", t.focus());
                        assert_eq!(t.win.cut_short(), None, "{what} :{trail}");
                        from != t.focus()
                    };
                    // En haut, puis chaque rangée jusqu'à son bout et retour, jusqu'en bas ; puis deux fois l'aller et retour.
                    while go(&mut t, Key::Up) {}
                    let mut rows = 1;
                    loop {
                        while go(&mut t, Key::Right) {}
                        while go(&mut t, Key::Left) {}
                        if !go(&mut t, Key::Down) { break }
                        rows += 1;
                    }
                    let low = t.there(".t-page.bas");
                    assert_eq!(low, many > 1 || extra, "{what} : les autres ordinateurs s'atteignent");
                    for _ in 0..2 {
                        let mut seen = false;
                        while go(&mut t, Key::Up) { if matches!(&*t.focus(), "connect" | "computer") { seen = true; assert!(!t.there(".t-page.bas"), "{what} : la page redescend") } }
                        assert!(!t.there(".t-page.bas"), "{what} : en haut, la page est redescendue");
                        let mut n = 1;
                        while go(&mut t, Key::Down) { seen |= matches!(&*t.focus(), "connect" | "computer"); n += 1 }
                        assert!(n >= rows.min(3) && t.there(".t-page.bas") == low && seen, "{what} : {n} rangées, {rows} à l'aller");
                    }
                }
            }
        }
    }
}

/// Une surface est ouverte devant l'accueil : toutes les touches y restent, dessous rien ne bouge et rien ne s'y lance ;
/// fermée, le foyer revient d'où l'on venait.
#[test]
fn une_surface_garde_toutes_les_touches() {
    for (place, os) in [(Place::Tv, false), (Place::Tv, true), (Place::Deck, false)] {
        for from in ["connect", "tout", "p2", "pc:deux"] {
            for what in ["demande", "avis", "tout"] {
                if what == "tout" && from != "tout" { continue }
                let mut t = Try::new(place);
                t.ui.os = os;
                t.wait(100.0);
                if !t.there(&format!("[data-id={from}]")) { continue }
                t.ui.update(&mut t.win, t.now);
                t.ui.go(from, &mut t.win);
                t.wait(500.0);
                assert_eq!(t.focus(), from, "{place:?}");
                t.orders();
                match what {
                    "demande" => t.ui.asked(Ask { id: String::new(), display: false, computer: "un".into(), from: "portable".into(), stops: Vec::new(), told: None }),
                    "avis" => { let mut w = t.ui.world.clone(); w.notice = Some(crate::vues::avis::Notice::Away { name: "PC du grenier".into() }); t.ui.set_world(w) }
                    _ => t.key(Key::Enter),
                }
                t.ui.frame(&mut t.win, t.now);
                t.wait(900.0);
                t.ui.frame(&mut t.win, t.now);
                let under = t.ui.covered();
                assert!(under.is_some() && t.ui.holds(&t.win), "{place:?} {from} {what} : le foyer entre dans la surface");
                for k in [Key::Down, Key::Down, Key::Right, Key::Right, Key::Up, Key::Left, Key::Up, Key::Up, Key::Left, Key::Down] {
                    t.key(k);
                    t.ui.frame(&mut t.win, t.now);
                    t.wait(400.0);
                    t.ui.frame(&mut t.win, t.now);
                    assert!(t.ui.covered() == under && t.ui.holds(&t.win), "{place:?} {from} {what} {k:?} : dessous, rien ne bouge");
                    assert_eq!(t.win.cut_short(), None, "{place:?} {from} {what} {k:?}");
                    assert!(t.orders().is_empty(), "{place:?} {from} {what} {k:?} : rien ne se lance");
                }
                t.key(Key::Escape);
                if what == "avis" { let mut w = t.ui.world.clone(); w.notice = None; t.ui.set_world(w) }
                t.wait(900.0);
                assert!(!t.orders().iter().any(|o| matches!(o, Order::Connect { .. })), "{place:?} {from} {what}");
                assert_eq!((t.ui.covered(), t.focus().as_str()), (None, from), "{place:?} {what} : le foyer revient");
            }
        }
    }
}

/// Prêté : la rangée reste, ternie, avec sa raison ; « Tout voir » se ferme, et rien ne s'ouvre ni ne se garde.
#[test]
fn prete_les_titres_restent_sans_s_ouvrir() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        t.wait(600.0);
        if place == Place::Tv { t.ui.focus = "tout".into() }
        t.ui.open_all();
        t.wait(600.0);
        assert!(t.there(".tout"));
        t.ui.world.machines[0].state = State::Lent("Prêté à Léo".into());
        t.wait(700.0);
        assert!(!t.there(".tout") && !t.there("[data-a=tout]") && !t.there("[data-id=tout]"), "{place:?}");
        assert!(if place == Place::Desk { t.win.text().contains("Titre b") } else { t.there("[data-id=ti-b]") } && t.there(if place == Place::Desk { ".l-ti.off" } else { ".t-ti.off" }), "{place:?}");
        if place == Place::Tv {
            assert_eq!(t.ui.focus, "ti-d", "le choix passe au dernier titre");
            t.ui.focus = "connect".into();
            t.wait(100.0);
        }
        assert!(t.win.text().contains(tx("link.titles.prete")), "{place:?} : {}", t.win.text());
        if place == Place::Desk {
            t.send(Event::Key { key: Key::Char('k'), ctrl: true, shift: false, repeat: false });
            t.send(Event::Text("titre c".into()));
            t.wait(200.0);
            let shut: Vec<String> = t.win.all(".pal [role=option][aria-disabled]", 0).iter().map(|n| t.win.dom.text_of(*n)).collect();
            assert!(shut.iter().any(|l| l.contains("PC du salon") && l.contains(tx("link.titles.prete"))) && !shut.iter().any(|l| l.contains(tx("link.titles.search.lancer"))), "elle les montre, avec leur raison : {shut:?}");
            t.orders();
            t.wait(600.0);
            t.click(".pal [role=option][aria-disabled]");
            assert!(t.orders().is_empty() && t.there(".pal"), "rien ne s'ouvre");
            t.key(Key::Escape);
            t.wait(300.0);
        }
        t.ui.connect(Some("b".into()));
        t.ui.favourite("b");
        t.ui.open_all();
        t.wait(200.0);
        assert!(t.orders().is_empty() && !t.there(".tout"), "{place:?}");
        t.ui.world.machines[0].state = State::Online;
        t.wait(700.0);
        assert!(!t.there(".tout"), "il ne revient pas tout seul");
    }
}

/// Un invité parcourt « Tout voir » : ni étoile, ni ouverture, et la fenêtre reste.
#[test]
fn un_invite_parcourt_tout_sans_rien_ouvrir() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        t.ui.world.machines[0].looks = Some("Camille vous montre ses jeux.".into());
        t.wait(700.0);
        t.orders();
        t.send(Event::Choose(if place == Place::Desk { "[data-a=tout]" } else { "[data-id=tout]" }.into()));
        t.wait(700.0);
        assert!(t.there(".tout") && !t.there(".tout [data-a=favori]"), "{place:?}");
        t.send(Event::Choose(if place == Place::Desk { ".tout [data-a=titre]" } else { ".tout [data-id=ti-b]" }.into()));
        t.wait(300.0);
        assert!(t.there(".tout") && t.orders().is_empty(), "{place:?}");
    }
}

/// Une liste qui arrive ou change d'ordre, « Tout voir » qui s'ouvre : rien n'est pris pendant une demi-seconde.
#[test]
fn un_titre_qui_vient_d_arriver_ne_prend_pas_l_appui() {
    let opens = |t: &mut Try| t.orders().iter().any(|o| matches!(o, Order::Connect { .. }));
    for place in [Place::Desk, Place::Tv] {
        let q = if place == Place::Desk { "[data-a=titre][data-v=c]" } else { "[data-id=ti-c]" };
        let mut t = Try::new(place);
        t.wait(600.0);
        if let Titles::Ready(l) = &mut t.ui.world.machines[0].titles { l.swap(1, 2) }
        t.wait(200.0);
        t.send(Event::Choose(q.into()));
        assert!(!opens(&mut t), "{place:?} : l'ordre vient de changer");
        t.ui.open_all();
        t.wait(200.0);
        t.send(Event::Choose(format!(".tout {q}")));
        assert!(!opens(&mut t) && t.there(".tout"), "{place:?} : la fenêtre vient de s'ouvrir");
        t.wait(600.0);
        t.send(Event::Choose(format!(".tout {q}")));
        assert!(opens(&mut t), "{place:?}");
    }
}

/// Une recherche sans résultat, « Effacer » appuyé deux fois : la liste revient sous le doigt, rien ne s'ouvre ni ne se garde.
#[test]
fn effacer_deux_fois_n_ouvre_pas_un_titre() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        t.ui.open_all();
        t.wait(700.0);
        t.ui.query = "introuvable".into();
        t.wait(700.0);
        assert!(t.there(".tv-rien"), "{place:?}");
        let clear = if place == Place::Desk { ".tout [data-a=efface]" } else { ".tout [data-id=efface]" };
        t.send(Event::Choose(clear.into()));
        t.wait(100.0);
        assert!(t.ui.query.is_empty() && !t.there(".tv-rien"), "{place:?}");
        if place == Place::Tv { t.key(Key::Enter) } else { t.click(".tout .tu:first-child .ti") }
        if place == Place::Desk { t.click(".tout .tu:first-child .fv") }
        assert!(!t.orders().iter().any(|o| matches!(o, Order::Connect { .. } | Order::Favourite { .. })) && t.there(".tout"), "{place:?}");
        t.wait(600.0);
        if place == Place::Tv { t.key(Key::Enter) } else { t.click(".tout .tu:first-child .ti") }
        assert!(t.orders().iter().any(|o| matches!(o, Order::Connect { .. })), "{place:?}");
    }
}

/// Un ordinateur trouvé s'ajoute pendant que le foyer est sur une tuile : elle le garde, et OK la prend, elle.
#[test]
fn un_ordinateur_qui_arrive_ne_prend_pas_la_place_d_un_autre() {
    let mut t = Try::new(Place::Tv);
    let add = |t: &mut Try, id: &str, at: usize| {
        let mut w = world();
        w.machines.push(Machine { id: "trois".into(), name: "Console".into(), ..Machine::default() });
        if !id.is_empty() { w.machines.insert(at, Machine { id: id.into(), name: "Voisin".into(), ..Machine::default() }) }
        t.ui.set_world(w);
        t.wait(200.0);
    };
    add(&mut t, "", 0);
    t.ui.go("pc:trois", &mut t.win);
    t.wait(200.0);
    add(&mut t, "voisin", 1);
    let on = |t: &Try| t.win.dom.nodes[t.win.find(".t-it.vu")].attr("data-id").unwrap_or("").to_string();
    assert_eq!((t.focus(), on(&t)), ("pc:trois".into(), "pc:trois".into()));
    t.orders();
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Shown { machine: "trois".into() }]);
}

/// « Mettre à jour quand même », « Tout mettre à jour » : pas dans la demi-seconde de l'avis.
#[test]
fn un_avis_de_mise_a_jour_attend_une_demi_seconde() {
    let mut t = Try::new(Place::Tv);
    t.ui.open(Kind::Notice, "");
    for act in ["majforce", "majtout", "majun"] { t.ui.notice_act(act, "") }
    assert!(!t.orders().iter().any(|o| matches!(o, Order::Notice { .. })));
    t.now += 600.0;
    t.ui.now = t.now;
    t.ui.notice_act("majtout", "");
    assert!(t.orders().iter().any(|o| matches!(o, Order::Notice { .. })));
}

/// Un bouton éteint garde le foyer, grisé et cerclé ; OK n'y fait rien.
#[test]
fn un_bouton_eteint_garde_le_foyer() {
    let mut t = Try::new(Place::Tv);
    let command = |off| vec![Command { act: "emprunter", label: "Emprunter".into(), main: true, off, ..Command::default() }];
    t.ui.world.machines[0].commands = command(false);
    t.wait(300.0);
    t.ui.go("connect", &mut t.win);
    t.ui.world.machines[0].commands = command(true);
    t.wait(300.0);
    assert!(t.there("[data-id=connect].eteint.vu"));
    t.orders();
    t.key(Key::Enter);
    assert!(t.orders().is_empty());
    // Un bouton secondaire non plus.
    t.ui.world.machines[0].commands.push(Command { act: "preter", label: "Prêter".into(), off: true, ..Command::default() });
    t.wait(300.0);
    t.send(Event::Choose("[data-id=preter]".into()));
    assert!(t.orders().is_empty());
}

/// Une panne joue Accroc ; une session finie faute d'activité, ou reprise ailleurs, joue Retour.
#[test]
fn une_fin_sans_panne_ne_sonne_pas_comme_un_echec() {
    for (broke, sound) in [(true, "snag"), (false, "back")] {
        let mut t = Try::new(Place::Tv);
        t.ui.orders.clear();
        t.ui.failed(crate::vues::parcours::View::X1, Default::default(), broke);
        let heard: Vec<_> = t.ui.orders.iter().filter_map(|o| if let Order::Sound(s) = o { Some(*s) } else { None }).collect();
        assert_eq!(heard, [sound]);
    }
}

/// Un écran en plus : il se propose, l'image entre, chaque geste va à l'ordinateur, et « Arrêter » revient d'un geste.
#[test]
fn cet_appareil_devient_un_ecran() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        let mut w = t.ui.world.clone();
        w.machines[0].takes_display = true;
        t.ui.set_world(w);
        t.wait(20.0);
        if place == Place::Desk {
            t.click("[data-a=plus]");
            t.click(".sf [data-a=ecran]");
            t.wait(400.0);
            t.click("[data-a=ecCote][data-v=\"0\"]");
            t.click("[data-a=ecGo]");
        } else {
            t.send(Event::Choose("[data-id=ecran]".into()));
            t.wait(400.0);
            t.send(Event::Choose("[data-id=ep-0]".into()));
            t.send(Event::Choose("[data-id=ecGo]".into()));
        }
        assert!(t.orders().contains(&Order::BecomeDisplay { machine: "un".into(), right: false }), "{place:?}");
        t.ui.stage(Step::FirstImages);
        t.wait(400.0);
        t.ui.first_image();
        // « Arrêter » prend le foyer à l'arrivée : un OK déjà parti ne l'arrête pas.
        for _ in 0..400 { if t.ui.mode != Mode::Display { t.wait(10.0) } }
        t.wait(100.0);
        t.key(Key::Enter);
        if t.there("[data-a=stop]") { t.click("[data-a=stop]") }
        assert!(t.ui.mode == Mode::Display && !t.orders().contains(&Order::StopDisplay), "{place:?}");
        t.wait(500.0);
        t.key(Key::Enter);
        assert_eq!(t.orders(), [Order::StopDisplay], "{place:?}");
        t.wait(3000.0);
        assert!(t.ui.mode == Mode::Display && t.ui.in_session() && !t.ui.holds_input() && t.there("[data-a=stop]"), "{place:?}");
        // Sans geste, l'image reste seule ; la première touche montre ; Retour cache, OK arrête.
        t.wait(4300.0);
        assert!(!t.there("[data-a=stop]") && !t.ui.shown(), "{place:?}");
        t.key(Key::Escape);
        assert!(t.orders().is_empty() && t.there("[data-a=stop]") && t.ui.shown());
        t.key(Key::Escape);
        assert!(t.orders().is_empty() && !t.there("[data-a=stop]"), "{place:?} : Retour n'arrête rien");
        t.key(Key::Enter);
        assert!(t.orders().is_empty() && t.there("[data-a=stop]"));
        t.key(Key::Enter);
        assert_eq!(t.orders(), [Order::StopDisplay]);
        // Un doigt au milieu va à l'ordinateur ; tiré depuis le bord haut, il montre « Arrêter ».
        t.wait(4300.0);
        t.ui.display_touch(crate::appli::Touch::Down, 400.0, 400.0, &t.win);
        t.ui.display_touch(crate::appli::Touch::Move, 400.0, 500.0, &t.win);
        t.wait(20.0);
        assert!(!t.there("[data-a=stop]"));
        t.ui.display_touch(crate::appli::Touch::Down, 400.0, 2.0, &t.win);
        t.ui.display_touch(crate::appli::Touch::Move, 400.0, 90.0, &t.win);
        t.wait(20.0);
        assert!(t.there("[data-a=stop]"));
        // Une session commence là-bas : il le dit, puis se referme, et l'accueil revient.
        t.ui.display_leaves("Une session commence".into());
        t.wait(20.0);
        assert!(t.text().contains("Une session commence") && !t.there("[data-a=stop]"));
        t.ui.session_over();
        t.wait(2600.0);
        assert!(t.ui.mode == Mode::Home && t.text().contains("n’est plus un écran"), "{place:?} : {}", t.text());
    }
}

/// Une vraie demande dit sa place et qui la fait, et ne s'accepte pas par un appui déjà parti.
#[test]
fn une_vraie_demande_d_ecran() {
    let ask = || Ask { id: "q".into(), display: true, computer: "un".into(), from: String::new(), stops: Vec::new(), told: Some((false, ["Atelier veut utiliser cet écran".into(), "à gauche des siens".into(), "Demande faite sur l’ordinateur.".into()], 42)) };
    let mut t = Try::new(Place::Desk);
    t.ui.asked(ask());
    t.wait(100.0);
    let name = t.ui.world.machines[0].name.clone();
    assert!(t.text().contains(&format!("vaut pour {name} seulement")), "{}", t.text());
    assert!(t.text().contains("à gauche des siens") && t.text().contains("Ne plus demander") && t.text().contains("42"), "{}", t.text());
    t.click("[data-a=demUne]");
    assert!(t.orders().is_empty());
    t.wait(700.0);
    t.click("[data-a=demUne]");
    assert_eq!(t.orders(), [Order::Answer("q".into(), crate::near::Reply::Once)]);
    assert!(t.ui.mode == Mode::Connecting && t.ui.display_of() == Some(&("un".into(), false)));
    let mut t = Try::new(Place::Desk);
    t.ui.asked(ask());
    t.wait(700.0);
    t.click("[data-a=demJamais]");
    assert_eq!(t.orders(), [Order::Answer("q".into(), crate::near::Reply::Never)]);
}
