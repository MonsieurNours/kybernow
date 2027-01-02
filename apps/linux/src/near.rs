//! Les appareils proches dans l'app Linux (docs/ecran-en-plus.md) : ce que `kybernow_ui::near` décide devient des actions et
//! un état de l'app. Ce que l'écran montre est dans `crystal` et `crystal_session`.

use std::time::{Duration, Instant};

use kybernow_ui::near::{Do, Reply, word};

use crate::app::{Action, App, Online, Screen, SessionUi};

/// Le temps de lire « Une session commence », avant de se refermer.
const LEAVES: Duration = Duration::from_millis(1100);

impl App {
    /// Les ordinateurs qui savent le faire, en ligne et à soi : ceux que l'app écoute. Celui dont cet appareil est l'écran le reste,
    /// même s'il ne répond plus aux relevés.
    pub fn near_computers(&self) -> Vec<&crate::model::Host> {
        self.store.hosts.iter().filter(|h| h.fingerprint.is_some() && !self.host_watch_only(&h.id) && (self.sessions.iter().any(|s| s.near.is_some() && s.host == h.id) || self.live.get(&h.id).is_some_and(|l| l.near.any() && matches!(l.online, Online::Online | Online::Away)))).collect()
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
    /// Aucune session : l'appareil peut devenir un écran, ou recevoir celle d'un autre. « La session continue sur… » n'en est plus une.
    pub fn near_free(&self) -> bool {
        !self.near_hidden && self.sessions.iter().all(SessionUi::passed)
    }
    /// Rien ici ne retient l'app : sortie de l'écran, elle ne reçoit plus rien et n'ouvre plus rien.
    pub fn near_idle(&self) -> bool {
        self.sessions.iter().all(|s| s.near.is_some() || s.passing || s.passed())
    }
    /// La page d'une session partie laisse la place : l'accueil dit la même chose.
    fn near_clear(&mut self) {
        if !self.near_free() { return }
        for id in self.sessions.iter().map(|s| s.id).collect::<Vec<_>>() { self.close_session(id); }
        if matches!(self.screen, Screen::Session | Screen::Settings | Screen::Gamepads) { self.go(Screen::Home) }
    }
    /// L'app n'est plus à l'écran (cachée, réduite, en arrière-plan, en veille), ou y revient. Elle ne se présente plus ; l'écran
    /// qui se préparait s'annule, et un écran en plus que personne ne voit n'en est plus un.
    pub fn near_hide(&mut self, hidden: bool) -> Vec<Action> {
        if std::mem::replace(&mut self.near_hidden, hidden) == hidden || !hidden { return Vec::new() }
        let l = self.near.leave();
        let mut acts = self.near_do(l);
        // La session qui venait n'a pas encore pris la suite : elle reste à l'autre.
        acts.extend(self.sessions.iter().filter(|s| s.near.is_some() || s.passing).map(|s| if s.passing { Action::NearGiveUp(s.id) } else { Action::Disconnect(s.id) }));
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
        // Une session ouverte ici : on n'attend plus celle d'un autre.
        if self.sessions.iter().any(|s| !s.passed()) { l.extend(self.near.stop_brings()) }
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
                Do::Knock | Do::Begin { .. } => self.near_clear(),
                Do::Open { computer, right, opened } => { self.near_clear(); acts.push(Action::OpenDisplay { computer, right, opened }) }
                Do::Pass { computer, opened } => { self.near_clear(); acts.push(Action::OpenPassage { computer, opened }) }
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
    /// « Reprendre ici », de l'accueil ou de la page du départ.
    pub fn near_bring(&mut self, host: &str) -> Vec<Action> {
        let l = self.near.bring(host, Instant::now());
        self.near_do(l)
    }
    pub fn near_stop_bring(&mut self, host: &str) -> Vec<Action> {
        let l = self.near.stop_bring(host, Some(Instant::now()));
        self.near_do(l)
    }
    /// Où en est la session d'un autre appareil qui vient ici ; `failed` : rien n'a changé chez lui.
    pub fn near_passage(&mut self, id: crate::app::SessionId, failed: bool) {
        if let Some(s) = self.session_by_mut(id) { (s.passing, s.not_passed) = (false, failed) }
    }
    /// La session d'ici est partie chez `to` : sa fin n'est pas une panne, et rien ne la rouvre.
    pub fn near_moved(&mut self, id: crate::app::SessionId, to: &str) {
        let Some(s) = self.session_by_mut(id) else { return };
        s.gone_to = Some(to.into());
        let host = s.host.clone();
        self.near.moved(&host, to);
    }
    /// Sa dernière phrase, si elle finit parce qu'elle est partie.
    pub fn ended_moved(&self, id: crate::app::SessionId) -> Option<String> {
        let s = self.session_by(id).filter(|s| !s.quit)?;
        Some(word("moved_text", &[("computer", &s.name)])).filter(|_| s.gone_to.is_some())
    }
    pub fn near_leaving_text(&self) -> Option<String> {
        self.near_leaves.map(|_| word("leaving", &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Layout, Phase};
    use crate::crystal::tests::Test;
    use crate::model::Profile;
    use kybernow_ui::appli::Mode;
    use kybernow_ui::near::{Able, Ask, Then};
    use serde_json::{Value, json};

    fn ready(l: Layout) -> Test {
        let mut t = Test::new(l);
        t.app.store.hosts[0].fingerprint = Some("sha".into());
        let live = t.app.live.get_mut("a").unwrap();
        (live.online, live.near) = (Online::Online, Able { screen: true, during: true, session: true, passes: true });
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
        // La session partie ailleurs ne fige pas le chemin : on quitte la maison, le relais prend la suite.
        let mut t = ready(Layout::Desktop);
        let id = play(&mut t);
        assert!(!t.app.near_far("a"));
        goes(&mut t, id);
        t.app.live.get_mut("a").unwrap().online = Online::Away;
        assert!(t.app.near_far("a"));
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

    // « Continuer sur… » et « Reprendre ici » (docs/envoyer.md).

    fn play(t: &mut Test) -> crate::app::SessionId {
        let id = t.app.new_session_id();
        let mut s = SessionUi::new(id, "a", "A", Profile::Jeu, false, false, 1);
        s.phase = Phase::Streaming;
        t.app.open_session(s);
        t.app.screen = Screen::Session;
        t.run(500.0);
        t.app.session_by_mut(id).unwrap().opened_at = Some(Instant::now());
        t.run(4000.0);
        t.run(100.0);
        id
    }
    /// La session part chez l'iPad, comme le cœur le dit.
    fn goes(t: &mut Test, id: crate::app::SessionId) {
        t.app.near_moved(id, "iPad");
        let why = t.app.ended_moved(id).unwrap();
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some(why) };
        t.run(1500.0);
    }
    fn pick(l: Layout, id: &str) -> String {
        if l == Layout::Desktop { format!("[data-a={id}]") } else { format!("[data-id={id}]") }
    }

    #[test]
    fn la_session_continue_ailleurs_puis_se_reprend() {
        for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = ready(l);
            let id = play(&mut t);
            t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Computer, true, None);
            t.run(600.0);
            let mut acts = t.choose("[data-a=sous][data-v=suite]");
            acts.extend(t.run(600.0));
            assert!(acts.contains(&Action::NearLook(true)) && t.text().contains("Rien ne se ferme sur l’ordinateur") && t.text().contains("où continuer") && !t.text().contains("Une fenêtre"), "{l:?} : {}", t.text());
            t.app.near_heard("a", Some(&json!({ "devices": [{ "id": "k", "name": "iPad", "kind": "tablet", "can": ["session"] }] })));
            t.run(300.0);
            assert_eq!(call(&t.choose("[data-a=envoie][data-v=k]")), [&json!({ "call": "ask", "to": "k", "what": "session" })], "{l:?}");
            t.app.near.answered("a", Then::Asked, &json!({ "code": 0, "value": { "id": "s", "what": "session", "to": "k", "to_name": "iPad", "state": "waiting" } }));
            t.run(300.0);
            assert!(t.text().contains("Demande envoyée à iPad") && t.has("[data-a=annuleEnvoi]"), "{l:?} : {}", t.text());
            // Il regarde : elle reste ici, et peut encore rester.
            t.app.near_heard("a", Some(&json!({ "asked": [], "watched": [{ "id": "s", "what": "session", "name": "iPad" }] })));
            t.run(900.0);
            assert!(t.text().contains("iPad prend la suite"), "{l:?} : {}", t.text());
            assert_eq!(call(&t.choose("[data-a=app][data-v=\"ecranstop:s\"]")), [&json!({ "call": "stop", "ask": "s" })]);
            goes(&mut t, id);
            let said = t.text();
            assert!(said.contains("La session continue sur iPad") && said.contains("Reprendre ici") && !said.contains("arrêtée") && !said.contains("Reprendre la main") && !said.contains("Réessayer") && !said.contains("journal"), "{l:?} : {said}");
            // La page dit la même chose que l'accueil, qui montre la réponse.
            let acts = t.choose("[data-a=reprendreici]");
            assert_eq!(call(&acts), [&json!({ "call": "ask", "what": "bring" })], "{l:?} : {acts:?}");
            t.run(1500.0);
            assert!(t.c.ui.mode == Mode::Home && t.app.sessions.is_empty() && t.text().contains("Demande envoyée à iPad"), "{l:?} : {}", t.text());
        }
    }

    /// Plus personne ne répond : la page le dit sur place, une fois, et ne se refait pas.
    #[test]
    fn la_page_du_depart_ne_tourne_pas_en_rond() {
        for l in [Layout::Desktop, Layout::Tv] {
            let mut t = ready(l);
            let id = play(&mut t);
            goes(&mut t, id);
            let since = |t: &Test| t.c.ui.step_since();
            let at = since(&t);
            for news in [Some(json!({})), None, Some(json!({})), None] {
                for _ in 0..5 {
                    assert!(t.app.near_heard("a", news.as_ref()).is_empty());
                    t.app.near_turn();
                    assert!(t.run(200.0).is_empty(), "{l:?}");
                }
            }
            t.app.live.get_mut("a").unwrap().online = Online::Offline;
            assert!(t.app.near_turn().is_empty() && t.run(300.0).is_empty());
            let turned = since(&t);
            assert!(turned > at && turned.unwrap() < at.unwrap() + 2000.0 && t.text().contains("La session continue sur iPad") && t.text().contains("Reprendre la main") && !t.text().contains("Reprendre ici"), "{l:?} : {}", t.text());
            // Revenu, puis parti chez un troisième : le nom suit, et un appui déjà parti ne fait pas l'autre geste.
            t.app.live.get_mut("a").unwrap().online = Online::Online;
            t.app.near_turn();
            t.app.near_heard("a", Some(&json!({ "session": { "id": "m", "name": "Salon" } })));
            t.run(50.0);
            assert!(t.text().contains("La session continue sur Salon") && t.text().contains("Reprendre ici"), "{l:?} : {}", t.text());
            assert!(t.choose("[data-a=reprendreici]").is_empty(), "{l:?} : trop tôt");
            t.app.near_heard("a", Some(&json!({})));
            t.run(900.0);
            let acts = t.choose("[data-a=reprendreici]");
            assert!(acts.iter().any(|a| matches!(a, Action::Connect { host, .. } if host == "a")) && call(&acts).is_empty(), "{l:?} : {acts:?}");
        }
    }

    #[test]
    fn l_accueil_propose_de_reprendre_ici() {
        for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let mut t = ready(l);
            t.app.near_heard("a", Some(&json!({ "session": { "id": "k", "name": "iPad" } })));
            t.run(600.0);
            assert!(t.text().contains("En session sur iPad") && t.text().contains("Reprendre ici") && t.text().contains("Reprendre la main"), "{l:?} : {}", t.text());
            // « Reprendre la main » ouvre comme avant.
            let acts = t.choose(&pick(l, "connecter"));
            assert!(!acts.is_empty() && call(&acts).is_empty(), "{l:?} : {acts:?}");
            let mut t = ready(l);
            t.app.near_heard("a", Some(&json!({ "session": { "can_ask": true } })));
            t.run(600.0);
            let main = if l == Layout::Desktop { "[data-a=reprendreici]" } else { "[data-id=connect]" };
            assert_eq!(call(&t.choose(main)), [&json!({ "call": "ask", "what": "bring" })], "{l:?}");
            t.run(600.0);
            assert!(t.text().contains("Demande envoyée à l’appareil en session") && !t.text().contains("Reprendre"), "{l:?} : {}", t.text());
            // Acceptée là-bas : une connexion ordinaire, puis la session.
            t.app.near.answered("a", Then::Brought { serial: 1 }, &json!({ "code": 0, "value": { "id": "b", "what": "bring", "state": "waiting" } }));
            let acts = t.app.near_heard("a", Some(&json!({ "asked": [{ "id": "b", "what": "bring", "to": "k", "to_name": "iPad", "state": "accepted", "ticket": "t" }] })));
            assert_eq!(call(&acts)[0]["call"], "open");
            t.run(900.0);
            assert!(t.c.ui.mode == Mode::Connecting, "{l:?} : {:?}", t.c.ui.mode);
            let l2 = t.app.near.answered("a", Then::Opened { right: true, turn: t.app.near.turn() }, &json!({ "code": 0, "value": { "near": "b" } }));
            assert!(matches!(&t.app.near_do(l2)[0], Action::OpenPassage { computer, .. } if computer == "a"));
        }
    }

    /// Une demande arrive pendant « La session continue sur… » : elle s'y voit. Acceptée, elle ouvre une connexion ordinaire.
    #[test]
    fn une_session_se_recoit_meme_sur_la_page_du_depart() {
        for l in [Layout::Desktop, Layout::Tv] {
            let mut t = ready(l);
            let id = play(&mut t);
            assert!(!t.app.near_free());
            goes(&mut t, id);
            assert!(t.app.near_free());
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "q", "what": "session", "from": { "id": "k", "name": "iPad" }, "stops": ["recording"], "expires_in": 60 } })));
            t.run(2500.0);
            assert!(t.text().contains("Continuer la session ici") && t.text().contains("L’enregistrement en cours s’arrêtera"), "{l:?} : {}", t.text());
            let acts = t.choose(&pick(l, "demUne"));
            assert_eq!(call(&acts)[0]["reply"], "once", "{l:?}");
            assert!(!acts.iter().any(|a| matches!(a, Action::Connect { .. })), "rien ne s'ouvre à côté du passage : {acts:?}");
            t.run(900.0);
            assert!(t.c.ui.mode == Mode::Connecting, "{l:?} : {:?}", t.c.ui.mode);
            assert_eq!(call(&t.choose(&pick(l, "annuler"))), Vec::<&Value>::new(), "son numéro n'est pas encore connu");
            let then = Then::Answered { yes: true, turn: t.app.near.turn() - 1, kept: None };
            let l = t.app.near.answered("a", then, &json!({ "code": 0, "value": { "id": "q", "what": "session", "state": "accepted", "ticket": "t" } }));
            assert_eq!(call(&t.app.near_do(l)), [&json!({ "call": "stop", "ask": "q" })]);
        }
    }

    /// Cachée ou verrouillée pendant que la session vient : elle reste à l'autre. Une fois ici, c'est une session ordinaire.
    #[test]
    fn partie_pendant_le_passage_la_session_reste_a_l_autre() {
        let mut t = ready(Layout::Desktop);
        let id = play(&mut t);
        t.app.session_by_mut(id).unwrap().passing = true;
        assert!(t.app.near_idle());
        assert_eq!(t.app.near_hide(true), [Action::NearGiveUp(id)]);
        t.app.near_hide(false);
        t.app.near_passage(id, false);
        assert!(!t.app.near_idle() && t.app.near_hide(true).is_empty());
    }

    #[test]
    fn une_session_ouverte_n_attend_plus_celle_d_un_autre() {
        let mut t = ready(Layout::Desktop);
        t.app.near_bring("a");
        t.app.near.answered("a", Then::Brought { serial: 1 }, &json!({ "code": 0, "value": { "id": "b", "what": "bring", "state": "waiting" } }));
        assert!(t.app.near_turn().is_empty() && t.app.near.bringing("a"));
        play(&mut t);
        assert_eq!(call(&t.app.near_turn()), [&json!({ "call": "stop", "ask": "b" })]);
    }

    #[test]
    fn un_passage_manque_n_est_pas_une_panne() {
        let mut t = ready(Layout::Desktop);
        let id = play(&mut t);
        t.app.near_passage(id, true);
        t.app.session_by_mut(id).unwrap().phase = Phase::Ended { error: Some("L’image d’A n’est pas arrivée.".into()) };
        t.run(1500.0);
        let said = t.text();
        assert!(said.contains("La session n’est pas passée ici") && said.contains("n’est pas arrivée") && said.contains("Reprendre la main") && !said.contains("arrêtée"), "{said}");
        assert!(t.choose("[data-a=relier]").iter().any(|a| matches!(a, Action::Connect { .. })));
    }

    /// On la demande à l'appareil en session : trois réponses, sans couvrir l'image, à la souris comme à la manette.
    #[test]
    fn en_session_on_repond_a_reprendre_ici() {
        for l in [Layout::Desktop, Layout::Tv] {
            let mut t = ready(l);
            play(&mut t);
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "z", "what": "bring", "from": { "id": "x", "name": "iPhone" }, "expires_in": 60 } })));
            t.run(900.0);
            assert!(t.text().contains("Continuer la session sur iPhone") && t.has(".ks-avis.trois"), "{l:?} : {}", t.text());
            let acts = t.choose("[data-a=app][data-v=\"ecrantoujours:z\"]");
            assert!(call(&acts)[0]["reply"] == "always" && acts.contains(&Action::Save), "{l:?} : {acts:?}");
        }
    }

    /// Les pages du passage, à regarder : `KN_VUES=dossier cargo test … vues_du_passage -- --ignored`.
    #[test]
    #[ignore = "à regarder"]
    fn vues_du_passage() {
        let dir = std::env::var("KN_VUES").expect("KN_VUES");
        for l in [Layout::Desktop, Layout::Handheld, Layout::Tv] {
            let shot = |t: &mut Test, n: &str| { t.c.ui.frame(&mut t.win, t.now); t.win.surface.pix.save_png(format!("{dir}/{l:?}-{n}.png")).unwrap(); };
            let mut t = ready(l);
            t.app.near_heard("a", Some(&json!({ "session": { "id": "k", "name": "iPad" } })));
            t.run(900.0);
            shot(&mut t, "accueil");
            let mut t = ready(l);
            let id = play(&mut t);
            t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Computer, true, None);
            t.run(600.0);
            shot(&mut t, "panneau");
            t.choose("[data-a=sous][data-v=suite]");
            t.app.near_heard("a", Some(&json!({ "devices": [{ "id": "k", "name": "iPad", "kind": "tablet", "can": ["session"] }, { "id": "m", "name": "Salon", "kind": "tv", "can": ["session"], "busy": true }] })));
            t.run(900.0);
            shot(&mut t, "choisir");
            t.c.ui.board.as_mut().unwrap().close();
            t.run(900.0);
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "z", "what": "bring", "from": { "id": "x", "name": "iPhone" }, "stops": ["share", "recording"], "expires_in": 60 } })));
            t.run(900.0);
            shot(&mut t, "avis");
            goes(&mut t, id);
            shot(&mut t, "depart");
            t.app.near_heard("a", Some(&json!({ "ask": { "id": "q", "what": "session", "from": { "id": "k", "name": "iPad" }, "stops": ["share", "recording"], "expires_in": 60 } })));
            t.run(2500.0);
            shot(&mut t, "demande");
        }
    }
}
