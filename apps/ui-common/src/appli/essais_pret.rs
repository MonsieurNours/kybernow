//! Les gestes du prêt et des consoles, joués sur de vrais écrans mis en page.

use super::*;
use crate::vues::SHEET;
use crate::vues::accueil::Title;
use crate::vues::consoles::{Account, Console, Consoles, Device, Power, Sheet, Snag};
use crate::vues::consoles_reglages::Prefs;
use crate::vues::pret::{App, Loan, View as Moment};

struct Try {
    ui: Ui,
    win: Window,
    now: f64,
}

fn account(id: &str) -> Account {
    Account { id: id.into(), name: format!("Compte {id}"), consoles: 1 }
}

fn world() -> World {
    let m = |id: &str, name: &str| Machine { id: id.into(), name: name.into(), os: "Windows 11".into(), ..Machine::default() };
    let console = |id: &str, name: &str, accounts: Vec<Account>, power: Power| Console { id: id.into(), name: name.into(), accounts, power, prefs: Prefs { keys: vec![vec!["Z".into()]; 26], ..Prefs::default() }, ..Console::default() };
    World {
        machines: vec![m("un", "PC du salon"), m("deux", "PC du grenier")],
        lists: vec!["Chez vous".into()],
        playstation: Consoles {
            list: vec![console("ps5", "PS5 du salon", vec![account("a"), account("b")], Power::Rest), console("ps4", "PS4 de la chambre", Vec::new(), Power::On)],
            accounts: vec![account("a"), account("b")],
            devices: vec![Device { id: "tele".into(), name: "Télé du salon".into(), tv: true }],
            ..Consoles::default()
        },
        ..World::default()
    }
}

fn loan() -> Loan {
    let app = |id: &str, app: bool| App { title: Title { id: id.into(), name: format!("Titre {id}"), app, initials: "T".into(), ..Title::default() }, big: None };
    Loan { host: "Camille".into(), friend: "Sam".into(), computer: "PC du bureau".into(), mine: "PC de Sam".into(), login: "sam".into(), apps: vec![app("jeu", false), app("steam", true), app("autre", false)], ..Loan::default() }
}

impl Try {
    fn new(place: Place) -> Try {
        crate::i18n::force_english(false);
        crate::textes::missing();
        let (w, h) = if place == Place::Desk { (1280.0, 800.0) } else { (1920.0, 1080.0) };
        let mut t = Try { ui: Ui::new(place, (w, h), world()), win: Window::new(SHEET, crate::cristal::Screen { w, h, k: 1.0, reduced: false }), now: 0.0 };
        t.wait(100.0);
        t
    }
    fn lend(place: Place, v: Moment, change: impl FnOnce(&mut Loan)) -> Try {
        crate::vues::dispo::show_all(true);
        let mut t = Try::new(place);
        let mut l = loan();
        l.ends = Some(t.now + v.lasts() * 1000.0);
        change(&mut l);
        t.ui.show_loan(v, l);
        t.wait(900.0);
        t
    }
    fn console(place: Place) -> Try {
        let mut t = Try::new(place);
        t.ui.show_console("ps5");
        t.wait(700.0);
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
        if n == NONE { String::new() } else { let n = &self.win.dom.nodes[n]; format!("{}{}", n.attr("data-a").unwrap_or(&n.tag), n.attr("data-v").filter(|v| !v.is_empty()).map_or(String::new(), |v| format!(":{v}"))) }
    }
}

// MARK: Le prêt

#[test]
fn emprunter_demande_le_mot_de_passe_une_fois() {
    let mut t = Try::lend(Place::Desk, Moment::Free, |_| {});
    t.click("[data-a=emprunter]");
    assert_eq!(t.ui.loan_view(), Some(Moment::Password));
    assert!(t.orders().is_empty(), "rien ne part sans mot de passe");
    t.wait(700.0);
    // Taper sans choisir de champ remplit celui qui a la main ; Entrée valide.
    t.click("[data-ch=mdp]");
    t.send(Event::Text("secret".into()));
    assert!(!t.win.dom.text_of(0).contains("secret"), "le mot de passe ne se lit pas");
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::Borrow { login: "sam".into(), password: "secret".into(), remember: false })]);
    // Refusé : la phrase, et le champ reprend la main.
    t.ui.loan_wrong(None);
    t.wait(100.0);
    assert!(t.there(".p-err") && t.focus() == "champ:mdp");
    t.send(Event::Text("x".into()));
    assert!(!t.ui.loan_mut().unwrap().wrong, "l'erreur s'efface dès que l'on retape");
    // Retenu, il ne se redemande pas.
    let mut t = Try::lend(Place::Desk, Moment::Free, |l| (l.password, l.remember) = ("secret".into(), true));
    t.click("[data-a=emprunter]");
    assert!(matches!(&t.orders()[..], [Order::Lend(LoanAsk::Borrow { remember: true, .. })]));
}

#[test]
fn une_demande_ne_s_accepte_pas_par_accident() {
    let mut t = Try::lend(Place::Desk, Moment::Home, |_| {});
    t.ui.show_loan(Moment::Request, loan());
    t.wait(50.0);
    t.key(Key::Enter);
    assert!(t.orders().is_empty(), "un appui déjà parti ne répond pas");
    t.wait(900.0);
    t.key(Key::Escape);
    assert!(t.orders().is_empty(), "Échap ne refuse pas à votre place");
    // Une autre demande à la même place : la demi-seconde repart.
    t.ui.loan_mut().unwrap().request = "deux".into();
    t.wait(300.0);
    t.click("[data-a=accepter]");
    assert!(t.orders().is_empty());
    t.wait(300.0);
    t.click("[data-a=accepter]");
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::Accept)]);
}

#[test]
fn le_decompte_avance_seul() {
    let mut t = Try::lend(Place::Desk, Moment::Waiting, |_| {});
    assert!(t.win.dom.text_of(0).contains("2:00"));
    assert!(t.ui.next() <= 1000.0, "l'app est rappelée à la seconde");
    t.wait(1000.0);
    assert!(t.win.dom.text_of(0).contains("1:59"));
    t.click("[data-a=annuler]");
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::StopAsking)]);
}

#[test]
fn le_lanceur_a_la_manette() {
    let mut t = Try::lend(Place::Tv, Moment::Launcher, |_| {});
    assert_eq!(t.focus(), "lance:0");
    t.key(Key::Right);
    t.key(Key::Right);
    t.key(Key::Right);
    assert_eq!(t.focus(), "lance:2", "la rangée ne boucle pas");
    assert!(t.there(".h-tu.vu[data-v=\"2\"]"));
    t.key(Key::Down);
    assert_eq!(t.focus(), "rendre");
    t.key(Key::Up);
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::Open { app: "autre".into() })]);
    t.key(Key::Escape);
    assert!(t.orders().is_empty());
}

#[test]
fn rendre_se_confirme() {
    let mut t = Try::lend(Place::Tv, Moment::Launcher, |_| {});
    t.key(Key::Escape);
    assert!(t.there(".h-dia") && t.orders().is_empty());
    assert_eq!(t.focus(), "garder", "« Annuler » a la main");
    t.key(Key::Right);
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::GiveBack)]);
    t.key(Key::Escape);
    assert!(!t.there(".h-dia"));
}

#[test]
fn un_avis_dans_la_session_laisse_la_session() {
    let mut t = Try::lend(Place::Desk, Moment::NoticeCancelled, |l| l.said = "Sam est prévenu.".into());
    assert!(t.ui.loan_view().unwrap().over_video());
    t.click("[data-a=compris]");
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::Close)]);
    assert_eq!(t.ui.mode, Mode::Session);
}

#[test]
fn l_arrivee_mene_a_la_session() {
    let mut t = Try::lend(Place::Desk, Moment::Arriving, |_| {});
    assert!(!t.there("[data-a=annuler]"), "le temps d'abord");
    t.wait(5000.0);
    t.click("[data-a=annuler]");
    t.key(Key::Escape);
    assert_eq!(t.orders(), [Order::Lend(LoanAsk::StopAsking), Order::Lend(LoanAsk::StopAsking)]);
    t.ui.loan_ready();
    t.key(Key::Escape);
    assert!(t.orders().is_empty(), "arrivé : plus rien à annuler");
    t.wait(200.0);
    assert!(t.win.dom.text_of(0).contains("Bonne partie, Sam"));
    t.wait(1500.0);
    assert_eq!(t.ui.mode, Mode::Session);
}

#[test]
fn chaque_moment_se_dit_dans_les_deux_langues() {
    use Moment::*;
    for en in [false, true] {
        for place in [Place::Desk, Place::Tv] {
            for v in [Free, Busy, Elsewhere, Locked, Off, Offline, Waiting, Declined, Silent, Cancelled, Preparing, Password, Code, Link, Add, Invitation, Watch, Watching, Arriving, Launcher, Playing, TakenBack, GivenBack, Dropped, Home, NewCode, HasCode, Request, Slot, GettingReady, Lent, TakingBack, Yours, Lost, Asleep, NoticeRequest, NoticeSlot, NoticeCancelled] {
                let mut t = Try::lend(place, v, |l| (l.slot, l.notice, l.until) = (Some("samedi".into()), true, "18 h".into()));
                crate::i18n::force_english(en);
                t.wait(50.0);
                let text = t.win.dom.text_of(0);
                assert!(!text.contains(['{', '}', '‹']), "{v:?} : {text}");
            }
        }
    }
    crate::i18n::force_english(false);
    assert!(crate::textes::missing().is_empty());
}

// MARK: Les consoles

#[test]
fn jouer_reveille_puis_ouvre() {
    let mut t = Try::console(Place::Desk);
    assert!(t.win.dom.text_of(0).contains("Réveiller et jouer"));
    t.click("[data-a=jouer]");
    assert_eq!(t.orders(), [Order::Console(ConsoleAsk::Play { console: "ps5".into(), account: "a".into() })]);
    assert_eq!(t.win.all(".cx li", 0).len(), 3, "le réveil est la première étape");
    t.ui.stage(Step::Connecting);
    t.wait(300.0);
    t.ui.stage(Step::FirstImages);
    t.wait(300.0);
    t.ui.block.set_picture(Some((16.0, 9.0)));
    t.ui.first_image();
    t.wait(1500.0);
    assert_eq!(t.ui.mode, Mode::Session);
    t.ui.console_over(true);
    t.wait(1200.0);
    assert!(t.win.dom.text_of(0).contains("La console se met en veille."));
    t.click("[data-a=accueil]");
    assert!(t.there("[data-a=reglages]"));
}

#[test]
fn annuler_ou_echouer_ramene_a_la_console() {
    let mut t = Try::console(Place::Desk);
    t.click("[data-a=jouer]");
    t.key(Key::Escape);
    assert_eq!(t.orders()[1], Order::Cancel);
    assert_eq!(t.ui.mode, Mode::Console);
    t.wait(700.0);
    t.click("[data-a=jouer]");
    t.ui.console_failed("La console ne répond pas.".into());
    t.wait(700.0);
    assert!(t.win.dom.text_of(0).contains("La console ne répond pas.") && t.there("[data-a=jouer]"));
}

#[test]
fn associer_du_compte_au_code() {
    let mut t = Try::console(Place::Desk);
    t.ui.show_console("ps4");
    t.wait(700.0);
    t.click(".l-act [data-a=associer]");
    t.wait(400.0);
    t.click("[data-a=prend][data-v=b]");
    t.wait(400.0);
    assert_eq!(t.focus(), "champ:code");
    t.send(Event::Text("4096-187".into()));
    t.key(Key::Enter);
    assert!(t.orders().is_empty(), "sept chiffres ne suffisent pas");
    t.send(Event::Text("39".into()));
    t.key(Key::Enter);
    assert_eq!(t.orders(), [Order::Console(ConsoleAsk::Pair { console: "ps4".into(), account: "b".into(), code: "40961873".into() })]);
    t.ui.paired(Err(Some(Snag::Code)));
    t.wait(100.0);
    assert!(t.there(".g-code.faux"));
    t.ui.paired(Err(None));
    t.wait(100.0);
    assert!(t.win.dom.text_of(0).contains("refuse ce compte"));
    t.ui.paired(Ok(()));
    t.wait(500.0);
    t.key(Key::Escape);
    t.wait(300.0);
    assert!(!t.there(".g-as"));
}

#[test]
fn le_code_a_la_telecommande() {
    let mut t = Try::console(Place::Tv);
    t.ui.open_consoles(Sheet::Code);
    t.wait(500.0);
    assert_eq!(t.focus(), "chiffre:1");
    for _ in 0..8 { t.key(Key::Enter) }
    assert_eq!(t.focus(), "codeok", "huit chiffres : la main passe au bouton");
    t.key(Key::Enter);
    assert!(matches!(&t.orders()[..], [Order::Console(ConsoleAsk::Pair { code, .. })] if code == "11111111"));
}

#[test]
fn recevoir_puis_fermer_arrete_l_attente() {
    let mut t = Try::console(Place::Desk);
    t.click("[data-a=liste]");
    t.wait(500.0);
    t.click("[data-a=recevoir]");
    t.ui.receiving(Some(("482913".into(), 300_000.0)));
    t.wait(900.0);
    let text = t.win.dom.text_of(0);
    assert!(text.contains("482") && text.contains("5:00"), "{text}");
    t.key(Key::Escape);
    let look = |b| Order::Console(ConsoleAsk::Look(b));
    let receive = |b| Order::Console(ConsoleAsk::Receive(b));
    assert_eq!(t.orders(), [look(true), receive(true), look(false), receive(false)]);
}

#[test]
fn retirer_un_compte_se_confirme() {
    let mut t = Try::console(Place::Desk);
    t.click("[data-a=liste]");
    t.wait(500.0);
    t.click("[data-a=retirecompte][data-v=b]");
    t.wait(500.0);
    assert!(t.win.dom.text_of(0).contains("Retirer le compte Compte b et sa console ?"));
    t.orders();
    t.click("[data-a=retirecompteok]");
    // La liste revient, à jour.
    assert_eq!(t.orders(), [Order::Console(ConsoleAsk::RemoveAccount { account: "b".into() }), Order::Console(ConsoleAsk::Look(true))]);
}

#[test]
fn les_reglages_d_une_console() {
    let mut t = Try::console(Place::Desk);
    t.click(".l-act [data-a=reglages]");
    t.wait(500.0);
    t.click("[data-a=def][data-v=\"2\"]");
    let p = |t: &Try| t.ui.console().unwrap().prefs.clone();
    assert_eq!((p(&t).definition, p(&t).mbit()), (2, 10));
    // Un curseur se tire, et se pousse aux flèches.
    let r = t.win.rect(t.win.find("[data-v=debit]")).unwrap();
    t.send(Event::Down(r[0] + r[2] - 1.0, r[1] + 20.0));
    t.send(Event::Move(r[0] + r[2] + 40.0, r[1] + 20.0));
    t.send(Event::Up(r[0] + r[2] + 40.0, r[1] + 20.0));
    assert_eq!(p(&t).bitrate, 100);
    t.key(Key::Left);
    assert_eq!(p(&t).bitrate, 99);
    t.orders();
    // Une touche attend la suivante, que l'app donne.
    t.click("[data-a=rub][data-v=commandes]");
    t.wait(500.0);
    t.click("[data-a=cle][data-v=\"0|0\"]");
    assert_eq!(t.orders(), [Order::Console(ConsoleAsk::Listen { console: "ps5".into(), button: "left_stick_up", at: 0 })]);
    assert_eq!(t.ui.listening(), Some(("left_stick_up", 0)));
    t.key(Key::Escape);
    assert_eq!(t.orders(), [Order::Console(ConsoleAsk::StopListening)]);
    assert!(t.ui.listening().is_none() && t.there(".g-reg"));
}

/// À la télé, un champ s'ouvre au clavier de l'écran, dans une feuille comme dans une fenêtre du prêt.
#[test]
fn les_champs_se_remplissent_a_la_manette() {
    let mut t = Try::console(Place::Tv);
    t.ui.open_consoles(Sheet::ByHand);
    t.wait(500.0);
    assert_eq!(t.focus(), "champ:id");
    t.key(Key::Enter);
    t.wait(300.0);
    for k in ["a", "z"] { t.send(Event::Choose(format!("[data-id=k-{k}]"))) }
    assert!(t.there(".sf.kb"));
    t.send(Event::Choose("[data-id=k_ok]".into()));
    t.wait(100.0);
    assert_eq!((t.ui.console_page().entry.id.clone().as_str(), t.focus().as_str(), t.there(".sf.kb")), ("az", "champ:id", false));
    let mut t = Try::lend(Place::Tv, Moment::Password, |_| {});
    t.send(Event::Choose("[data-ch=mdp]".into()));
    t.wait(300.0);
    t.send(Event::Choose("[data-id=k-q]".into()));
    t.key(Key::Escape);
    t.wait(100.0);
    assert!(!t.there(".sf.kb") && t.ui.loan_view() == Some(Moment::Password), "Retour ferme le clavier, pas la fenêtre");
}

/// Trois consoles et aucun ordinateur : toutes s'atteignent, et les réglages de l'app aussi.
#[test]
fn d_une_console_a_l_autre() {
    for place in [Place::Desk, Place::Tv] {
        let mut t = Try::new(place);
        let mut w = world();
        w.machines.clear();
        for i in 0..4 { w.playstation.list.push(Console { id: format!("c{i}"), name: format!("PS5 {i}"), accounts: vec![account("a")], ..Console::default() }) }
        t.ui.set_world(w);
        let mut seen = vec!["ps5".to_string()];
        t.ui.show_console("ps5");
        for _ in 0..5 {
            t.wait(700.0);
            assert!(t.there("[data-a=reglagesapp]"));
            t.send(Event::Choose("[data-a=console]".into()));
            seen.push(t.ui.console().unwrap().id.clone());
        }
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), 6);
    }
}

// MARK: Rien n'agit dessous

const ARROWS: [Key; 11] = [Key::Down, Key::Down, Key::Right, Key::Right, Key::Up, Key::Left, Key::Up, Key::Up, Key::Left, Key::Down, Key::Right];

/// Une feuille des consoles garde toutes les flèches : la page de la console ne bouge pas et rien ne s'y lance ; fermée, on
/// retrouve la même page, avec un choix à l'écran.
#[test]
fn une_feuille_des_consoles_garde_toutes_les_touches() {
    use Sheet::*;
    for place in [Place::Tv, Place::Deck, Place::Desk] {
        for s in [Which, SignIn, Wait, ByHand, Code, Refused, Paired, List, Rename, Remove, Send, SendCode, Sent, Receive, Received] {
            let mut t = Try::console(place);
            t.ui.show_sheet(s, false);
            t.ui.frame(&mut t.win, t.now);
            t.wait(900.0);
            t.ui.frame(&mut t.win, t.now);
            t.orders();
            let under = t.ui.covered();
            assert!(under.is_some(), "{place:?} {s:?}");
            for k in ARROWS {
                t.key(k);
                t.ui.frame(&mut t.win, t.now);
                t.wait(400.0);
                t.ui.frame(&mut t.win, t.now);
                assert!(t.ui.covered() == under && (t.win.focused() == NONE || t.ui.holds(&t.win)), "{place:?} {s:?} {k:?} : {}", t.focus());
                if t.win.focused() != NONE { assert_eq!(t.win.cut_short(), None, "{place:?} {s:?} {k:?}") }
                let o = t.orders();
                assert!(!o.iter().any(|o| matches!(o, Order::Connect { .. } | Order::Lend(_) | Order::Command { .. })) && !o.iter().any(|o| matches!(o, Order::Console(ConsoleAsk::Play { .. }))), "{place:?} {s:?} {k:?} : {o:?}");
            }
            for _ in 0..5 { if t.ui.console_sheet().is_some() { t.key(Key::Escape); t.wait(700.0) } }
            assert!(t.ui.console_sheet().is_none() && t.ui.on_console() && t.ui.covered().is_none(), "{place:?} {s:?} : la feuille se ferme");
            if place != Place::Desk { assert!(t.win.focused() != NONE, "{place:?} {s:?} : un choix reste") }
        }
    }
}

/// Une fenêtre du prêt, pareil : les flèches y restent, le moment ne change pas, rien ne part.
#[test]
fn une_fenetre_du_pret_garde_toutes_les_touches() {
    use Moment::*;
    for place in [Place::Tv, Place::Deck, Place::Desk] {
        for v in [Password, Code, Link, Add, Invitation, Watch, NewCode, HasCode, Request, Slot, TakingBack, Yours, TakenBack, GivenBack, Dropped] {
            let mut t = Try::lend(place, v, |l| { l.code = "731402".into(); l.screens = vec![(None, "1920 × 1080".into()), (None, "2560 × 1440".into())] });
            t.ui.frame(&mut t.win, t.now);
            t.wait(700.0);
            t.ui.frame(&mut t.win, t.now);
            t.orders();
            for k in ARROWS {
                t.key(k);
                t.ui.frame(&mut t.win, t.now);
                t.wait(300.0);
                t.ui.frame(&mut t.win, t.now);
                assert!(t.ui.loan_view() == Some(v) && t.orders().is_empty(), "{place:?} {v:?} {k:?}");
                let n = t.win.focused();
                let front = t.win.find(".h-dia");
                if n == NONE { continue }
                assert!(front == NONE || t.win.within(n, front), "{place:?} {v:?} {k:?} : le foyer est passé derrière, {}", t.focus());
                assert_eq!(t.win.cut_short(), None, "{place:?} {v:?} {k:?}");
            }
        }
    }
}

/// L'ordinateur d'un ami prêté à quelqu'un d'autre, verrouillé, coupé ou éteint : à la télécommande, OK ramène à l'accueil.
#[test]
fn sans_rien_a_choisir_un_bouton_ramene_a_l_accueil() {
    for v in [Moment::Elsewhere, Moment::Locked, Moment::Off, Moment::Offline] {
        for place in [Place::Tv, Place::Deck] {
            let mut t = Try::lend(place, v, |_| {});
            assert!(t.win.dom.nodes.get(t.win.focused()).is_some_and(|n| n.attr("data-a") == Some("fermer")), "{v:?}");
            t.key(Key::Enter);
            t.wait(600.0);
            assert_eq!(t.ui.mode, Mode::Home, "{v:?}");
        }
        assert_eq!(Try::lend(Place::Desk, v, |_| {}).win.find(".h-ui [data-a=fermer]"), NONE, "à l'ordinateur, la maquette");
    }
}
