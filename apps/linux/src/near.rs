//! Les appareils proches dans l'app Linux (docs/ecran-en-plus.md) : ce que `kybernow_ui::near` décide devient des actions et
//! un état de l'app. Ce que l'écran montre est dans `crystal` et `crystal_session`.

use std::time::{Duration, Instant};

use kybernow_ui::near::{Do, Reply, word};

use crate::app::{Action, App, Online, Screen};

/// Le temps de lire « Une session commence », avant de se refermer.
const LEAVES: Duration = Duration::from_millis(1100);

impl App {
    /// Les ordinateurs qui savent le faire, en ligne et à soi : ceux que l'app écoute. Celui dont cet appareil est l'écran le reste,
    /// même s'il ne répond plus aux relevés.
    pub fn near_computers(&self) -> Vec<&crate::model::Host> {
        self.store.hosts.iter().filter(|h| h.fingerprint.is_some() && !self.host_watch_only(&h.id) && (self.sessions.iter().any(|s| s.near.is_some() && s.host == h.id) || self.live.get(&h.id).is_some_and(|l| l.near.screen && matches!(l.online, Online::Online | Online::Away)))).collect()
    }
    /// Par où joindre cet ordinateur : vrai, par le relais. Pendant qu'on est son écran, le chemin du départ se garde, même si un
    /// relevé échoue : le réseau de la maison n'y mènerait pas.
    pub fn near_far(&mut self, id: &str) -> bool {
        let now = self.live.get(id).is_some_and(|l| l.online == Online::Away);
        let held = self.sessions.iter().any(|s| s.near.is_some() && s.host == id);
        let far = self.near_paths.entry(id.into()).or_insert(now);
        if !held { *far = now }
        *far
    }
    /// Aucune session : l'appareil peut devenir un écran.
    pub fn near_free(&self) -> bool {
        !self.near_hidden && self.sessions.is_empty()
    }
    /// L'app n'est plus à l'écran (cachée, réduite, en arrière-plan, en veille), ou y revient. Elle ne se présente plus ; l'écran
    /// qui se préparait s'annule, et un écran en plus que personne ne voit n'en est plus un.
    pub fn near_hide(&mut self, hidden: bool) -> Vec<Action> {
        if std::mem::replace(&mut self.near_hidden, hidden) == hidden || !hidden { return Vec::new() }
        self.near.request = None;
        let l = self.near.drop_opening();
        let mut acts = self.near_do(l);
        acts.extend(self.near_session(None).map(Action::Disconnect));
        acts
    }
    /// Les gestes de cette session vont à l'ordinateur. Un écran en plus : de sa première image à son départ.
    pub fn near_lets(&self, s: &crate::app::SessionUi) -> bool {
        s.near.is_none() || s.phase == crate::app::Phase::Streaming && s.opened_at.is_some() && self.near_leaves.is_none()
    }
    /// À chaque tour : qui l'on écoute, et l'écran qui devait se retirer.
    pub fn near_turn(&mut self) -> Vec<Action> {
        let l: Vec<_> = self.near_computers().into_iter().map(|h| (h.id.clone(), h.name.clone(), h.fingerprint.clone().unwrap_or_default())).collect();
        self.near.follow(l);
        // Les accords sont chez chaque ordinateur : relus à l'ouverture des réglages de l'app.
        let open = self.screen == Screen::Settings && self.settings_global;
        if std::mem::replace(&mut self.near_reads, open) != open && open {
            let l = self.near.read_agreements();
            return self.near_do(l);
        }
        if self.near_leaves.is_some_and(|t| t.elapsed() >= LEAVES) {
            self.near_leaves = None;
            return self.near_session(None).into_iter().map(Action::Disconnect).collect();
        }
        // Retiré de l'app, un ordinateur perd ses accords.
        let mut l = self.near.known(&self.store.hosts.iter().filter_map(|h| h.fingerprint.as_deref()).collect());
        l.extend(self.near.owed());
        l.extend(self.near.tick(Instant::now()));
        self.near_do(l)
    }
    fn near_session(&self, computer: Option<&str>) -> Option<crate::app::SessionId> {
        self.sessions.iter().find(|s| s.near.is_some() && computer.is_none_or(|c| s.host == c)).map(|s| s.id)
    }

    pub fn near_heard(&mut self, computer: &str, news: Option<&serde_json::Value>) -> Vec<Action> {
        // Cachée : ce qui était déjà en route ne montre rien et n'ouvre rien.
        if self.near_hidden { return Vec::new() }
        let mut l = self.near.heard(computer, news);
        l.extend(self.near.granted());
        self.near_do(l)
    }
    pub fn near_do(&mut self, l: Vec<Do>) -> Vec<Action> {
        let mut acts = Vec::new();
        for d in l {
            match d {
                Do::Ask(a) => acts.push(Action::Near(a)),
                // Ce qui couvre l'accueil s'en va, sauf ce que l'on tape.
                Do::Knock | Do::Begin { .. } => if self.near_free() && matches!(self.screen, Screen::Settings | Screen::Gamepads) { self.go(Screen::Home) },
                Do::Open { computer, right, opened } => acts.push(Action::OpenDisplay { computer, right, opened }),
                Do::Problem(t) | Do::Say(t) => self.toast(t),
                Do::Leaving(c) => if self.near_session(Some(&c)).is_some() { {
                    self.near_leaves = Some(Instant::now());
                    acts.push(Action::NearRelease);
                } },
                Do::End(c) => acts.extend(self.near_session(Some(&c)).map(Action::Disconnect)),
                Do::Keep => {
                    self.store.app.near = self.near.given();
                    acts.push(Action::Save);
                }
            }
        }
        acts
    }
    pub fn near_answer(&mut self, id: &str, r: Reply) -> Vec<Action> {
        let l = self.near.answer(id, r);
        self.near_do(l)
    }
    /// « {appareil} veut ajouter un écran » : la demande qui arrive pendant la session ouverte sur cet ordinateur.
    pub fn near_adds(&self, host: &str) -> Option<&kybernow_ui::near::Request> {
        self.near.request.as_ref().filter(|r| r.adds && r.computer == host)
    }
    pub fn near_leaving_text(&self) -> Option<String> {
        self.near_leaves.map(|_| word("leaving", &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Layout, Phase, SessionUi};
    use crate::crystal::tests::Test;
    use crate::model::Profile;
    use kybernow_ui::appli::Mode;
    use kybernow_ui::near::{Able, Ask, Then};
    use serde_json::{Value, json};

    fn ready(l: Layout) -> Test {
        let mut t = Test::new(l);
        t.app.store.hosts[0].fingerprint = Some("sha".into());
        let live = t.app.live.get_mut("a").unwrap();
        (live.online, live.near) = (Online::Online, Able { screen: true, during: true });
        t.app.near_turn();
        t.run(1500.0);
        t
    }
    fn call(a: &[Action]) -> Vec<&Value> {
        a.iter().filter_map(|a| if let Action::Near(Ask::Call { call, .. }) = a { Some(call) } else { None }).collect()
    }
    fn open(t: &mut Test, right: bool) -> crate::app::SessionId {
        let id = t.app.new_session_id();
        let mut s = SessionUi::new(id, "a", "A", Profile::Jeu, false, false, 1);
        s.near = Some(right);
        s.phase = Phase::Streaming;
        t.app.near.opened();
        t.app.open_session(s);
        t.app.screen = Screen::Session;
        t.run(500.0);
        t.app.session_by_mut(id).unwrap().opened_at = Some(Instant::now());
        t.run(4000.0);
        id
    }

    #[test]
    fn l_app_se_propose_puis_s_arrete() {
        for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = ready(l);
            let acts = if l == Layout::Desktop {
                t.choose("[data-a=plus]");
                t.run(400.0);
                t.choose(".sf [data-a=ecran]");
                t.run(600.0);
                t.choose("[data-a=ecGo]")
            } else {
                t.choose("[data-id=ecran]");
                t.run(600.0);
                t.choose("[data-id=ecGo]")
            };
            assert_eq!(call(&acts), [&json!({ "call": "ask", "what": "screen", "place": "right" })], "{l:?}");
            // Tant que l'écran se prépare, la connexion reste à l'écran.
            t.run(900.0);
            assert!(t.c.ui.mode == Mode::Connecting, "{l:?} : {:?}", t.c.ui.mode);
            let id = open(&mut t, true);
            assert!(t.c.ui.mode == Mode::Display && !t.c.ui.holds_input(), "{l:?} : {:?}", t.c.ui.mode);
            t.c.ui.event(kybernow_ui::appli::Event::Move(600.0, 300.0), &mut t.win, t.now);
            t.run(50.0);
            assert!(t.text().contains("Écran de droite"), "{l:?} : {}", t.text());
            let acts = t.choose("[data-a=stop]");
            assert!(acts.iter().any(|a| matches!(a, Action::Disconnect(i) if *i == id)), "{l:?} : {acts:?}");
            t.app.close_session(id);
            t.app.go(Screen::Home);
            t.run(3000.0);
            assert!(t.c.ui.mode == Mode::Home && t.text().contains("n’est plus un écran"), "{l:?} : {}", t.text());
        }
    }

    #[test]
    fn annuler_rien_ne_s_ouvre() {
        let mut t = ready(Layout::Desktop);
        let acts = t.app.near.offer("a", true);
        t.app.near_do(acts);
        t.c.ui.start_display("a".into(), true);
        t.run(400.0);
        assert!(t.c.ui.mode == Mode::Connecting);
        t.choose("[data-a=annuler]");
        t.run(900.0);
        assert!(t.app.near.opening.is_none() && t.c.ui.mode == Mode::Home);
        // Une erreur pendant la préparation ramène aussi à l'accueil, avec sa raison.
        let acts = t.app.near.offer("a", true);
        t.app.near_do(acts);
        t.c.ui.start_display("a".into(), true);
        t.run(400.0);
        let l = t.app.near.answered("a", Then::Offered { right: true, turn: t.app.near.turn() }, &json!({ "code": 1, "kind": "locked", "error": "x" }));
        t.app.near_do(l);
        t.run(400.0);
        assert!(t.c.ui.mode == Mode::Home && t.text().contains("Déverrouillez"), "{}", t.text());
    }

    #[test]
    fn une_demande_arrive_meme_sur_les_reglages() {
        for l in [Layout::Desktop, Layout::Tv] {
            let mut t = ready(l);
            t.app.open_settings(true, Screen::Home);
            t.run(600.0);
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "q", "what": "screen", "place": "left", "expires_in": 60 } })));
            t.run(900.0);
            assert!(t.text().contains("veut utiliser cet écran") && t.text().contains("à gauche des siens") && t.text().contains("Demande faite sur l’ordinateur"), "{l:?} : {}", t.text());
            let acts = t.choose(if l == Layout::Desktop { "[data-a=demToujours]" } else { "[data-id=demToujours]" });
            assert_eq!(call(&acts)[0]["reply"], "always", "{l:?}");
            assert!(acts.contains(&Action::Save) && !t.app.store.app.near["given"].as_array().unwrap().is_empty());
            // Retirée là-bas avant la réponse, elle s'en va.
            let mut t = ready(l);
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "q", "what": "screen" } })));
            t.run(900.0);
            t.app.near_heard("a", Some(&json!({})));
            t.run(900.0);
            assert!(!t.text().contains("veut utiliser cet écran"), "{l:?}");
        }
    }

    #[test]
    fn une_session_commence_et_l_ecran_se_retire() {
        let mut t = ready(Layout::Desktop);
        t.c.ui.start_display("a".into(), false);
        let id = open(&mut t, false);
        t.app.near_heard("a", Some(&json!({ "receiving": ["n"], "leaving": ["n"] })));
        t.run(50.0);
        assert!(t.text().contains("Une session commence"), "{}", t.text());
        assert!(t.app.near_turn().is_empty());
        t.app.near_leaves = Some(Instant::now() - LEAVES);
        assert_eq!(t.app.near_turn(), [Action::Disconnect(id)]);
    }

    /// Cachée près de l'horloge, réduite ou en veille : plus d'écran que personne ne regarde.
    #[test]
    fn cachee_l_app_se_retire() {
        let mut t = ready(Layout::Desktop);
        assert!(t.app.near_free() && t.app.near_hide(false).is_empty());
        let l = t.app.near.offer("a", true);
        t.app.near_do(l);
        t.app.near_hide(true);
        assert!(t.app.near.opening.is_none() && !t.app.near_free());
        // « Toujours accepter » ne fait rien naître derrière.
        let known = json!({ "ask": { "id": "q", "what": "screen", "known": true } });
        assert!(t.app.near_heard("a", Some(&known)).is_empty() && t.app.near.opening.is_none() && t.app.near.request.is_none());
        t.app.near_hide(false);
        t.c.ui.start_display("a".into(), true);
        let id = open(&mut t, true);
        assert_eq!(t.app.near_hide(true), [Action::Disconnect(id)]);
        assert!(t.app.near_hide(true).is_empty(), "une fois");
    }

    #[test]
    fn l_ordinateur_de_l_ecran_reste_suivi() {
        let mut t = ready(Layout::Desktop);
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        assert!(t.app.near_computers().is_empty());
        open(&mut t, true);
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        assert_eq!(t.app.near_computers().len(), 1);
    }

    /// Ouvert par le relais, un relevé échoue : le chemin reste celui du départ, jusqu'à la fin de l'écran.
    #[test]
    fn le_chemin_du_relais_se_garde_pendant_l_ecran() {
        let mut t = ready(Layout::Desktop);
        t.app.live.get_mut("a").unwrap().online = Online::Away;
        assert!(t.app.near_far("a"));
        let id = open(&mut t, true);
        t.app.live.get_mut("a").unwrap().online = Online::Offline;
        assert!(t.app.near_far("a"));
        t.app.close_session(id);
        assert!(!t.app.near_far("a"));
    }

    #[test]
    fn rien_ne_part_avant_l_image_ni_pendant_le_depart() {
        let mut t = ready(Layout::Desktop);
        t.c.ui.start_display("a".into(), true);
        let id = open(&mut t, true);
        let lets = |t: &Test| t.app.near_lets(t.app.session_by(id).unwrap());
        assert!(lets(&t));
        let at = t.app.session_by_mut(id).unwrap().opened_at.take();
        assert!(!lets(&t));
        t.app.session_by_mut(id).unwrap().opened_at = at;
        t.app.near_heard("a", Some(&json!({ "receiving": ["n"] })));
        let acts = t.app.near_heard("a", Some(&json!({ "receiving": ["n"], "leaving": ["n"] })));
        assert!(!lets(&t) && acts.contains(&Action::NearRelease), "{acts:?}");
    }

    #[test]
    fn en_session_un_autre_appareil_s_ajoute_et_se_retire() {
        for l in [Layout::Desktop, Layout::Tv] {
            let mut t = ready(l);
            let id = t.app.new_session_id();
            let mut s = SessionUi::new(id, "a", "A", Profile::Jeu, false, false, 1);
            s.phase = Phase::Streaming;
            t.app.open_session(s);
            t.app.screen = Screen::Session;
            t.run(500.0);
            t.app.session_by_mut(id).unwrap().opened_at = Some(Instant::now());
            t.run(4000.0);
            t.run(100.0);
            t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Computer, true, None);
            t.run(600.0);
            let mut acts = t.choose("[data-a=sous][data-v=ecran]");
            acts.extend(t.run(600.0));
            assert!(acts.contains(&Action::NearLook(true)), "{l:?} : {acts:?}");
            assert!(t.text().contains("Ouvrez KyberNow Link sur l’appareil"), "{l:?} : {}", t.text());
            t.app.near_heard("a", Some(&json!({ "devices": [{ "id": "k", "name": "iPad", "kind": "tablet", "can": ["screen"] }, { "id": "m", "name": "Salon", "kind": "tv", "can": ["screen"], "busy": true }] })));
            t.run(300.0);
            let acts = t.choose("[data-a=demandeEcran][data-v=k]");
            assert_eq!(call(&acts), [&json!({ "call": "ask", "to": "k", "what": "screen", "place": "right" })], "{l:?}");
            t.app.near.answered("a", Then::Asked, &json!({ "code": 0, "value": { "id": "q", "what": "screen", "to": "k", "to_name": "iPad", "state": "waiting" } }));
            t.run(300.0);
            assert!(t.text().contains("Demande envoyée à iPad"), "{l:?} : {}", t.text());
            assert_eq!(call(&t.choose("[data-a=annuleEcran]")), [&json!({ "call": "stop", "ask": "q" })]);
            // Une demande qui arrive pendant la session : elle dit qui, et attend la réponse.
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "z", "what": "screen", "adds": true, "from": { "id": "x", "name": "iPhone", "code": "AB12-CD34" } } })));
            t.run(100.0);
            assert!(t.choose("[data-a=app][data-v=\"ecranoui:z\"]").is_empty(), "un appui déjà parti");
            t.run(900.0);
            assert!(t.text().contains("iPhone (AB12-CD34) veut ajouter un écran"), "{l:?} : {}", t.text());
            let acts = t.choose("[data-a=app][data-v=\"ecranoui:z\"]");
            assert_eq!((call(&acts)[0]["ask"].as_str(), call(&acts)[0]["reply"].as_str()), (Some("z"), Some("once")), "{l:?}");
        }
    }
}
