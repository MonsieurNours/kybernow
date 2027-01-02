//! Les appareils proches dans l'app du téléviseur (docs/ecran-en-plus.md) : ce que `kybernow_ui::near` décide devient des actions et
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
        self.store.hosts.iter().filter(|h| h.fingerprint.is_some() && !self.host_watch_only(&h.id) && (self.session.as_ref().is_some_and(|s| s.near.is_some() && s.host == h.id) || self.live.get(&h.id).is_some_and(|l| l.near.any() && matches!(l.online, Online::Online | Online::Away)))).collect()
    }
    /// Par où joindre cet ordinateur : vrai, par le relais. Pendant qu'on est son écran, le chemin du départ se garde, même si un
    /// relevé échoue : le réseau de la maison n'y mènerait pas.
    pub fn near_far(&mut self, id: &str) -> bool {
        let now = self.live.get(id).is_some_and(|l| l.online == Online::Away);
        let held = self.session.iter().any(|s| s.near.is_some() && s.host == id);
        let far = self.near_paths.entry(id.into()).or_insert(now);
        if !held { *far = now }
        *far
    }
    /// Aucune session : l'appareil peut devenir un écran, ou recevoir celle d'un autre. « La session continue sur… » n'en est plus une.
    pub fn near_free(&self) -> bool {
        !self.near_hidden && self.session.iter().all(SessionUi::passed)
    }
    /// Rien ici ne retient l'app : sortie de l'écran, elle ne reçoit plus rien et n'ouvre plus rien.
    pub fn near_idle(&self) -> bool {
        self.session.iter().all(|s| s.near.is_some() || s.passing || s.passed())
    }
    /// La page d'une session partie laisse la place : l'accueil dit la même chose.
    fn near_clear(&mut self) {
        if !self.near_free() { return }
        self.session = None;
        if matches!(self.screen, Screen::Session | Screen::Settings | Screen::Gamepads) { self.go(Screen::Home) }
    }
    /// L'app n'est plus à l'écran (cachée, réduite, en arrière-plan, en veille), ou y revient. Elle ne se présente plus ; l'écran
    /// qui se préparait s'annule, et un écran en plus que personne ne voit n'en est plus un.
    pub fn near_hide(&mut self, hidden: bool) -> Vec<Action> {
        if std::mem::replace(&mut self.near_hidden, hidden) == hidden || !hidden { return Vec::new() }
        let l = self.near.leave();
        let mut acts = self.near_do(l);
        // La session qui venait n'a pas encore pris la suite : elle reste à l'autre.
        acts.extend(self.session.iter().filter(|s| s.near.is_some() || s.passing).map(|s| if s.passing { Action::NearGiveUp } else { Action::Disconnect }));
        acts
    }
    /// Les gestes de cette session vont à l'ordinateur. Un écran en plus : de sa première image à son départ.
    pub fn near_lets(&self, s: &crate::app::SessionUi) -> bool {
        s.near.is_none() || s.phase == crate::app::Phase::Streaming && s.streamed && self.near_leaves.is_none()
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
            return self.near_session(None).then_some(Action::Disconnect).into_iter().collect();
        }
        // Retiré de l'app, un ordinateur perd ses accords.
        let mut l = self.near.known(&self.store.hosts.iter().filter_map(|h| h.fingerprint.as_deref()).collect());
        l.extend(self.near.owed());
        // Une session ouverte ici : on n'attend plus celle d'un autre.
        if self.session.iter().any(|s| !s.passed()) { l.extend(self.near.stop_brings()) }
        l.extend(self.near.tick(Instant::now()));
        self.near_do(l)
    }
    fn near_session(&self, computer: Option<&str>) -> bool {
        self.session.as_ref().is_some_and(|s| s.near.is_some() && computer.is_none_or(|c| s.host == c))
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
                Do::Leaving(c) => if self.near_session(Some(&c)) { {
                    self.near_leaves = Some(Instant::now());
                    acts.push(Action::NearRelease);
                } },
                Do::End(c) => acts.extend(self.near_session(Some(&c)).then_some(Action::Disconnect)),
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
    pub fn near_passage(&mut self, failed: bool) {
        if let Some(s) = self.session.as_mut() { (s.passing, s.not_passed) = (false, failed) }
    }
    /// La session d'ici est partie chez `to` : sa fin n'est pas une panne, et rien ne la rouvre.
    pub fn near_moved(&mut self, to: &str) {
        let Some(s) = self.session.as_mut() else { return };
        s.gone_to = Some(to.into());
        let host = s.host.clone();
        self.near.moved(&host, to);
    }
    /// Sa dernière phrase, si elle finit parce qu'elle est partie.
    pub fn ended_moved(&self) -> Option<String> {
        let s = self.session.as_ref().filter(|s| !s.quit)?;
        Some(word("moved_text", &[("computer", &s.name)])).filter(|_| s.gone_to.is_some())
    }
    pub fn near_leaving_text(&self) -> Option<String> {
        self.near_leaves.map(|_| word("leaving", &[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Phase;
    use crate::crystal::tests::Test;
    use crate::model::Profile;
    use kybernow_ui::appli::Mode;
    use kybernow_ui::near::{Able, Ask, Then};
    use serde_json::{Value, json};

    fn ready() -> Test {
        let mut t = Test::new();
        t.app.store.hosts[0].fingerprint = Some("sha".into());
        let id = t.app.store.hosts[0].id.clone();
        let live = t.app.live.entry(id).or_default();
        (live.online, live.near) = (Online::Online, Able { screen: true, during: true, session: true, passes: true });
        t.app.near_turn();
        t.run(1500.0);
        t
    }
    fn id(t: &Test) -> String {
        t.app.store.hosts[0].id.clone()
    }
    fn call(a: &[Action]) -> Vec<&Value> {
        a.iter().filter_map(|a| if let Action::Near(Ask::Call { call, .. }) = a { Some(call) } else { None }).collect()
    }
    fn open(t: &mut Test, near: Option<bool>) {
        let h = id(t);
        let mut s = SessionUi::new(&h, "A", Profile::Jeu, false);
        (s.near, s.phase) = (near, Phase::Streaming);
        t.app.near.opened();
        t.app.session = Some(s);
        t.app.screen = Screen::Session;
        t.run(500.0);
        t.app.session.as_mut().unwrap().streamed = true;
        t.run(4000.0);
    }

    #[test]
    fn la_tele_devient_un_ecran_puis_s_arrete() {
        let mut t = ready();
        t.choose("[data-id=ecran]");
        t.run(600.0);
        t.choose("[data-id=ep-0]");
        t.run(100.0);
        let acts = t.choose("[data-id=ecGo]");
        assert_eq!(call(&acts), [&json!({ "call": "ask", "what": "screen", "place": "left" })]);
        t.run(900.0);
        assert!(t.c.ui.mode == Mode::Connecting, "{:?}", t.c.ui.mode);
        open(&mut t, Some(false));
        assert!(t.c.ui.mode == Mode::Display && !t.c.ui.holds_input(), "{:?}", t.c.ui.mode);
        // La première touche montre, OK arrête.
        t.run(4300.0);
        assert!(!t.has("[data-a=stop]"));
        let mut acts = t.c.nav(&mut t.app, crate::app::Nav::Back, &mut t.win, t.now);
        acts.extend(t.run(50.0));
        assert!(t.has("[data-a=stop]") && !acts.contains(&Action::Disconnect) && t.text().contains("Écran de gauche"), "{}", t.text());
        let mut acts = t.c.nav(&mut t.app, crate::app::Nav::Ok, &mut t.win, t.now);
        acts.extend(t.run(50.0));
        assert!(acts.contains(&Action::Disconnect), "{acts:?}");
        t.app.session = None;
        t.app.go(Screen::Home);
        t.run(3000.0);
        assert!(t.c.ui.mode == Mode::Home && t.text().contains("n’est plus un écran"), "{}", t.text());
    }

    #[test]
    fn une_demande_se_repond_a_la_telecommande() {
        let mut t = ready();
        let h = id(&t);
        t.app.near_heard(&h, Some(&json!({ "ask": { "id": "q", "what": "screen", "from": { "id": "k", "name": "Portable" }, "expires_in": 60 } })));
        t.run(900.0);
        assert!(t.text().contains("veut utiliser cet écran") && t.text().contains("Demande envoyée depuis Portable"), "{}", t.text());
        let mut acts = t.c.nav(&mut t.app, crate::app::Nav::Ok, &mut t.win, t.now);
        acts.extend(t.run(50.0));
        assert_eq!(call(&acts)[0]["reply"], "once");
        let l = t.app.near.answered(&h, Then::Answered { yes: true, turn: t.app.near.turn(), kept: None }, &json!({ "code": 1, "error": "Trop tard", "kind": "unknown" }));
        t.app.near_do(l);
        t.run(900.0);
        assert!(t.c.ui.mode == Mode::Home && t.text().contains("Trop tard"), "{}", t.text());
    }

    #[test]
    fn en_session_un_autre_appareil_s_ajoute() {
        let mut t = ready();
        let h = id(&t);
        open(&mut t, None);
        t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Computer, true, None);
        t.run(600.0);
        let mut acts = t.choose("[data-a=sous][data-v=ecran]");
        acts.extend(t.run(600.0));
        assert!(acts.contains(&Action::NearLook(true)), "{acts:?}");
        t.app.near_heard(&h, Some(&json!({ "devices": [{ "id": "k", "name": "iPad", "kind": "tablet", "can": ["screen"] }] })));
        t.run(400.0);
        let acts = t.choose("[data-a=demandeEcran][data-v=k]");
        assert_eq!(call(&acts)[0]["to"], "k");
    }

    /// Une autre app passe devant : l'ouverture en cours s'annule, l'écran en plus se retire.
    #[test]
    fn en_arriere_plan_la_tele_se_retire() {
        let mut t = ready();
        let h = id(&t);
        let l = t.app.near.offer(&h, true);
        t.app.near_do(l);
        t.app.near_hide(true);
        assert!(t.app.near.opening.is_none() && !t.app.near_free());
        t.app.near_hide(false);
        t.c.ui.start_display(h, true);
        open(&mut t, Some(true));
        assert!(t.app.near_lets(t.app.session.as_ref().unwrap()));
        t.app.session.as_mut().unwrap().streamed = false;
        assert!(!t.app.near_lets(t.app.session.as_ref().unwrap()));
        assert_eq!(t.app.near_hide(true), [Action::Disconnect]);
    }

    // « Continuer sur… » et « Reprendre ici » (docs/envoyer.md).

    fn goes(t: &mut Test) {
        t.app.near_moved("iPad");
        let why = t.app.ended_moved().unwrap();
        t.app.session.as_mut().unwrap().phase = Phase::Ended { error: Some(why) };
        t.run(1500.0);
    }

    #[test]
    fn la_session_part_de_la_tele_puis_y_revient() {
        let mut t = ready();
        let h = id(&t);
        open(&mut t, None);
        t.c.ui.board.as_mut().unwrap().panel(kybernow_ui::vues::session::Pan::Computer, true, None);
        t.run(600.0);
        let mut acts = t.choose("[data-a=sous][data-v=suite]");
        acts.extend(t.run(600.0));
        assert!(acts.contains(&Action::NearLook(true)), "{acts:?}");
        t.app.near_heard(&h, Some(&json!({ "devices": [{ "id": "k", "name": "iPad", "kind": "tablet", "can": ["session"] }] })));
        t.run(300.0);
        assert_eq!(call(&t.choose("[data-a=envoie][data-v=k]")), [&json!({ "call": "ask", "to": "k", "what": "session" })]);
        t.app.near_heard(&h, Some(&json!({ "asked": [], "watched": [{ "id": "s", "what": "session", "name": "iPad" }] })));
        t.run(900.0);
        assert!(t.text().contains("iPad prend la suite"), "{}", t.text());
        goes(&mut t);
        let said = t.text();
        assert!(said.contains("La session continue sur iPad") && said.contains("Reprendre ici") && !said.contains("arrêtée") && !said.contains("Reprendre la main"), "{said}");
        // La télécommande y est déjà : OK reprend, et l'accueil montre la réponse.
        let mut acts = t.c.nav(&mut t.app, crate::app::Nav::Ok, &mut t.win, t.now);
        acts.extend(t.run(50.0));
        assert_eq!(call(&acts), [&json!({ "call": "ask", "what": "bring" })], "{acts:?}");
        t.run(1500.0);
        assert!(t.c.ui.mode == Mode::Home && t.app.session.is_none() && t.text().contains("Demande envoyée à iPad"), "{}", t.text());
        t.app.near.answered(&h, Then::Brought { serial: 1 }, &json!({ "code": 0, "value": { "id": "b", "what": "bring", "state": "waiting" } }));
        t.app.near_heard(&h, Some(&json!({ "asked": [{ "id": "b", "what": "bring", "to": "k", "to_name": "iPad", "state": "accepted", "ticket": "t" }] })));
        t.run(900.0);
        assert!(t.c.ui.mode == Mode::Connecting, "{:?}", t.c.ui.mode);
        let l = t.app.near.answered(&h, Then::Opened { right: true, turn: t.app.near.turn() }, &json!({ "code": 0, "value": { "near": "b" } }));
        assert!(matches!(&t.app.near_do(l)[0], Action::OpenPassage { .. }));
    }

    #[test]
    fn la_page_du_depart_ne_tourne_pas_en_rond() {
        let mut t = ready();
        let h = id(&t);
        open(&mut t, None);
        goes(&mut t);
        let at = t.c.ui.step_since();
        for news in [Some(json!({})), None, Some(json!({})), None] {
            for _ in 0..5 {
                assert!(t.app.near_heard(&h, news.as_ref()).is_empty() && t.app.near_turn().is_empty());
                assert!(t.run(200.0).is_empty());
            }
        }
        let turned = t.c.ui.step_since();
        assert!(turned > at && turned.unwrap() < at.unwrap() + 2000.0 && t.text().contains("Reprendre la main") && !t.text().contains("Reprendre ici"), "{}", t.text());
        assert!(t.choose("[data-a=reprendreici]").iter().any(|a| matches!(a, Action::Connect { .. })));
    }

    /// La télé reçoit, même sur la page du départ ; une autre app passe devant pendant le passage : la session reste à l'autre.
    #[test]
    fn la_tele_recoit_une_session() {
        let mut t = ready();
        let h = id(&t);
        open(&mut t, None);
        goes(&mut t);
        t.app.near_heard(&h, Some(&json!({ "ask": { "id": "q", "what": "session", "from": { "id": "k", "name": "Mac" }, "expires_in": 60 } })));
        t.run(2500.0);
        assert!(t.text().contains("Continuer la session ici"), "{}", t.text());
        let mut acts = t.c.nav(&mut t.app, crate::app::Nav::Ok, &mut t.win, t.now);
        acts.extend(t.run(900.0));
        assert!(call(&acts)[0]["reply"] == "once" && t.c.ui.mode == Mode::Connecting, "{acts:?}");
        open(&mut t, None);
        t.app.session.as_mut().unwrap().passing = true;
        assert_eq!(t.app.near_hide(true), [Action::NearGiveUp]);
        t.app.near_hide(false);
        t.app.near_passage(true);
        t.app.session.as_mut().unwrap().phase = Phase::Ended { error: Some("Elle n’est pas arrivée.".into()) };
        t.run(1500.0);
        assert!(t.text().contains("La session n’est pas passée ici") && t.text().contains("Reprendre la main"), "{}", t.text());
    }
}
