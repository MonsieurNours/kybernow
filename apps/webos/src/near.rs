//! Les appareils proches dans l'app du téléviseur (docs/ecran-en-plus.md) : ce que `kybernow_ui::near` décide devient des actions et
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
        self.store.hosts.iter().filter(|h| h.fingerprint.is_some() && !self.host_watch_only(&h.id) && (self.session.as_ref().is_some_and(|s| s.near.is_some() && s.host == h.id) || self.live.get(&h.id).is_some_and(|l| l.near.screen && matches!(l.online, Online::Online | Online::Away)))).collect()
    }
    /// Par où joindre cet ordinateur : vrai, par le relais. Pendant qu'on est son écran, le chemin du départ se garde, même si un
    /// relevé échoue : le réseau de la maison n'y mènerait pas.
    pub fn near_far(&mut self, id: &str) -> bool {
        let now = self.live.get(id).is_some_and(|l| l.online == Online::Away);
        let held = self.session.as_ref().is_some_and(|s| s.near.is_some() && s.host == id);
        let far = self.near_paths.entry(id.into()).or_insert(now);
        if !held { *far = now }
        *far
    }
    /// Aucune session : l'appareil peut devenir un écran.
    pub fn near_free(&self) -> bool {
        !self.near_hidden && self.session.is_none()
    }
    /// L'app n'est plus à l'écran (cachée, réduite, en arrière-plan, en veille), ou y revient. Elle ne se présente plus ; l'écran
    /// qui se préparait s'annule, et un écran en plus que personne ne voit n'en est plus un.
    pub fn near_hide(&mut self, hidden: bool) -> Vec<Action> {
        if std::mem::replace(&mut self.near_hidden, hidden) == hidden || !hidden { return Vec::new() }
        self.near.request = None;
        let l = self.near.drop_opening();
        let mut acts = self.near_do(l);
        acts.extend(self.near_session(None).then_some(Action::Disconnect));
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
                Do::Knock | Do::Begin { .. } => if self.near_free() && matches!(self.screen, Screen::Settings | Screen::Gamepads) { self.go(Screen::Home) },
                Do::Open { computer, right, opened } => acts.push(Action::OpenDisplay { computer, right, opened }),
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
    use crate::app::{Phase, SessionUi};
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
        (live.online, live.near) = (Online::Online, Able { screen: true, during: true });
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
}
