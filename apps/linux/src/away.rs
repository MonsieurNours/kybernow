//! « Je ne suis pas devant l'ordinateur » : l'empreinte se compare une fois, puis l'identifiant et le mot de passe choisis à
//! l'installation partent à cet ordinateur, et à lui seul. Quitter la page oublie tout ; une réponse d'avant n'ajoute rien.

use crate::app::{Action, AddStep, App, Screen};
use crate::model::Host;
use kybernow_ui::textes::tx;

#[derive(Clone, Default)]
pub struct Away {
    /// L'ordinateur dont on demande l'empreinte.
    probing: Option<(String, u16)>,
    pub user: String,
    pub password: String,
    /// Le mot de passe est refusé.
    pub wrong: bool,
    pub busy: bool,
    attempt: u32,
}

impl Away {
    /// L'empreinte se lit : le code ne sert plus, et ne se montre plus.
    pub fn reads(&self) -> bool {
        self.probing.is_some()
    }
}

// Le mot de passe ne s'écrit nulle part, un journal compris.
impl std::fmt::Debug for Away {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Away").field("probing", &self.probing).field("busy", &self.busy).finish_non_exhaustive()
    }
}

impl Away {
    /// Plus rien de tapé, et plus aucune réponse attendue.
    pub fn forgotten(&self) -> Away {
        Away { attempt: self.attempt + 1, ..Away::default() }
    }
}

/// Ce que l'ordinateur a dit de l'identifiant et du mot de passe.
#[derive(Clone, Debug, PartialEq)]
pub enum SignedIn {
    Yes(Box<Host>),
    Wrong,
    Said(String),
}

impl App {
    /// Le code ne sert plus. Une empreinte déjà comparée le reste ; sinon l'ordinateur donne la sienne, sans rien recevoir.
    pub fn away_start(&mut self) -> Vec<Action> {
        if self.screen != Screen::Add || self.add.step != AddStep::Code || self.add.away.probing.is_some() { return Vec::new() }
        self.add.away = self.add.away.forgotten();
        if let Some((address, port, fingerprint)) = self.add.verified.clone() {
            self.add.step = AddStep::Access { address, port, fingerprint };
            self.go(Screen::Add);
            return vec![Action::StopPairing];
        }
        let Some(f) = self.add.only.as_ref().and_then(|a| self.found.iter().find(|f| f.address == *a)) else {
            // Il vient de quitter le réseau.
            self.away_gone();
            return vec![Action::StopPairing];
        };
        let (address, port) = (f.address.clone(), f.port);
        self.add.away.probing = Some((address.clone(), port));
        self.add.code.clear();
        vec![Action::StopPairing, Action::AwayProbe { address, port }]
    }

    /// L'empreinte que présente l'ordinateur : à comparer à l'œil. Une autre que celle qu'il annonce arrête tout.
    pub fn away_probed(&mut self, address: String, port: u16, fingerprint: Option<String>) {
        if self.screen != Screen::Add || self.add.step != AddStep::Code || self.add.away.probing != Some((address.clone(), port)) { return }
        self.add.away.probing = None;
        let Some(fingerprint) = fingerprint else { return self.away_gone() };
        let said = self.found.iter().find(|f| f.address == address && f.port == port).and_then(|f| f.fingerprint.clone());
        self.add.differs = said.is_some() && !kybernow_rules::fingerprint::same_opt(said.as_deref(), Some(&fingerprint));
        (self.add.step, self.add.message) = (AddStep::AwayVerify { address, port, fingerprint }, None);
        self.go(Screen::Add);
    }

    /// L'ordinateur n'est plus là : on le dit, et la liste revient.
    fn away_gone(&mut self) {
        self.add.step = AddStep::List;
        self.go(Screen::Add);
        self.toast(tx("link.start.address.nothingAnswersAtThisAddress").to_string());
    }

    /// Les quatre groupes sont les mêmes : l'identifiant et le mot de passe se demandent.
    pub fn away_compared(&mut self) {
        let AddStep::AwayVerify { address, port, fingerprint } = self.add.step.clone() else { return };
        self.add.away = self.add.away.forgotten();
        self.add.step = AddStep::Access { address, port, fingerprint };
        self.go(Screen::Add);
    }

    /// Ils partent à l'ordinateur qui a cette empreinte, et à aucun autre.
    pub fn sign_in(&mut self) -> Vec<Action> {
        let AddStep::Access { address, port, fingerprint } = self.add.step.clone() else { return Vec::new() };
        let name = self.add_name(&address);
        let a = &mut self.add.away;
        let user = a.user.trim().to_string();
        if a.busy || user.is_empty() || a.password.is_empty() { return Vec::new() }
        (a.busy, a.wrong, a.attempt) = (true, false, a.attempt + 1);
        vec![Action::SignIn { attempt: a.attempt, name, address, port, fingerprint, user, password: a.password.clone() }]
    }

    /// L'ordinateur a répondu. Ajouté, il se garde tout de suite.
    pub fn signed_in(&mut self, attempt: u32, r: SignedIn) -> Vec<Action> {
        let a = &mut self.add.away;
        if !a.busy || a.attempt != attempt || self.screen != Screen::Add || !matches!(self.add.step, AddStep::Access { .. }) { return Vec::new() }
        a.busy = false;
        match r {
            SignedIn::Wrong => a.wrong = true,
            SignedIn::Said(why) => self.toast(why),
            SignedIn::Yes(host) => {
                self.add.away = a.forgotten();
                self.pair_accepted(*host);
                // Une session tourne : il est gardé, et la page n'attend plus rien.
                if let AddStep::Access { .. } = self.add.step { self.add.step = AddStep::List }
                return vec![Action::Save];
            }
        }
        Vec::new()
    }

    /// Son nom sur le réseau, sinon son adresse.
    pub fn add_name(&self, address: &str) -> String {
        self.found.iter().find(|f| f.address == address).map_or_else(|| address.to_string(), |f| f.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Target;
    use crate::crystal_steps::obey;

    fn host(address: &str, fingerprint: &str) -> Host {
        serde_json::from_value(serde_json::json!({ "id": "neuf", "name": "Atelier", "address": address, "port": 9443, "fingerprint": fingerprint, "user": "moi", "password": "secret", "settings": {} })).unwrap()
    }

    /// Le code d'un ordinateur du réseau, qui annonce `AA`.
    fn asking() -> App {
        let mut app = App::new(crate::model::Store::default(), crate::app::Layout::Desktop);
        app.found = vec![crate::app::Found { name: "Atelier".into(), address: "192.0.2.40".into(), port: 9443, fingerprint: Some("sha256:aa".into()) }];
        app.start_add();
        app.add.only = Some("192.0.2.40".into());
        app
    }
    fn probe() -> Action {
        Action::AwayProbe { address: "192.0.2.40".into(), port: 9443 }
    }

    #[test]
    fn l_empreinte_se_compare_avant_que_rien_ne_parte() {
        let mut app = asking();
        assert_eq!(obey(&mut app, "va", "a6", 0), vec![Action::StopPairing, probe()]);
        assert!(obey(&mut app, "va", "a6", 0).is_empty(), "une fois");
        app.away_probed("192.0.2.41".into(), 9443, Some("sha256:aa".into()));
        assert_eq!(app.add.step, AddStep::Code, "un autre ordinateur");
        app.away_probed("192.0.2.40".into(), 9443, Some("sha256:aa".into()));
        assert!(matches!(app.add.step, AddStep::AwayVerify { .. }) && !app.add.differs);
        (app.add.away.user, app.add.away.password) = ("moi".into(), "secret".into());
        assert!(obey(&mut app, "accesok", "", 0).is_empty(), "pas encore comparée");
        obey(&mut app, "va", "a8", 0);
        assert!(matches!(app.add.step, AddStep::Access { .. }) && app.add.away.password.is_empty());
        assert!(obey(&mut app, "accesok", "", 0).is_empty(), "rien de tapé");
        (app.add.away.user, app.add.away.password) = (" moi ".into(), "faux".into());
        let acts = obey(&mut app, "accesok", "", 0);
        let Some(Action::SignIn { attempt, fingerprint, user, .. }) = acts.first().cloned() else { panic!("{acts:?}") };
        assert!(fingerprint == "sha256:aa" && user == "moi" && obey(&mut app, "accesok", "", 0).is_empty(), "une demande à la fois");
        app.signed_in(attempt, SignedIn::Wrong);
        assert!(app.add.away.wrong && !app.add.away.busy && app.store.hosts.is_empty());
        let Some(Action::SignIn { attempt: again, .. }) = obey(&mut app, "accesok", "", 0).pop() else { panic!() };
        app.signed_in(attempt, SignedIn::Yes(Box::new(host("192.0.2.40", "sha256:aa"))));
        assert!(app.store.hosts.is_empty(), "une réponse d'avant");
        assert_eq!(app.signed_in(again, SignedIn::Yes(Box::new(host("192.0.2.40", "sha256:aa")))), [Action::Save], "il se garde tout de suite");
        assert!(app.store.hosts.len() == 1 && matches!(app.add.step, AddStep::Added(_)) && app.add.away.password.is_empty());
    }

    #[test]
    fn une_autre_empreinte_arrete_tout() {
        let mut app = asking();
        app.away_start();
        app.away_probed("192.0.2.40".into(), 9443, Some("sha256:bb".into()));
        assert!(app.add.differs);
        obey(&mut app, "va", "a8", 0);
        assert!(matches!(app.add.step, AddStep::AwayVerify { .. }), "elle ne s'accepte pas");
        // Il ne répond pas : la liste revient.
        let mut app = asking();
        app.away_start();
        app.away_probed("192.0.2.40".into(), 9443, None);
        assert!(app.add.step == AddStep::List && app.toast.is_some());
        // Il a quitté le réseau entre-temps : pareil, sans rien lui demander.
        let mut app = asking();
        app.found.clear();
        assert_eq!(app.away_start(), vec![Action::StopPairing]);
        assert!(app.add.step == AddStep::List && app.toast.is_some());
    }

    #[test]
    fn quitter_oublie_le_mot_de_passe() {
        let mut app = asking();
        // Ajouté par son adresse : l'empreinte est déjà comparée.
        app.add.verified = Some(("192.0.2.50".into(), 9443, "sha256:cc".into()));
        assert_eq!(app.away_start(), vec![Action::StopPairing]);
        assert!(matches!(&app.add.step, AddStep::Access { fingerprint, .. } if fingerprint == "sha256:cc"));
        (app.add.away.user, app.add.away.password) = ("moi".into(), "secret".into());
        let Some(Action::SignIn { attempt, .. }) = app.sign_in().pop() else { panic!() };
        assert!(!format!("{:?}", app.add).contains("secret"));
        app.back();
        assert!(app.add.step == AddStep::List && app.add.away.password.is_empty());
        app.signed_in(attempt, SignedIn::Yes(Box::new(host("192.0.2.50", "sha256:cc"))));
        assert!(app.store.hosts.is_empty());
        // La vérification aussi.
        let mut app = asking();
        app.away_start();
        app.back();
        app.away_probed("192.0.2.40".into(), 9443, Some("sha256:aa".into()));
        assert!(!matches!(app.add.step, AddStep::AwayVerify { .. }));
        let _ = app.activate(Target::VerifyOk);
        assert!(!matches!(app.add.step, AddStep::Access { .. }));
    }
    /// Les vraies pages : le code, la comparaison, l'accès, puis l'ordinateur ajouté.
    #[test]
    fn les_pages_se_suivent() {
        use kybernow_ui::vues::parcours::View;
        let mut t = crate::crystal::tests::Test::new(crate::app::Layout::Desktop);
        t.app.store = Default::default();
        t.app.found = asking().found;
        t.app.activate(Target::AddCard);
        t.run(900.0);
        t.app.activate(Target::Found(0));
        t.app.pair_asked("192.0.2.40", "482913".into());
        t.run(900.0);
        assert!(t.text().replace([' ', '\n'], "").contains("482913"));
        assert!(t.choose("[data-v=a6]").contains(&probe()));
        t.run(300.0);
        // Une réponse à la demande de code, partie juste avant, ne le remet pas.
        t.app.pair_asked("192.0.2.40", "482913".into());
        t.run(100.0);
        assert!(!t.text().replace([' ', '\n'], "").contains("482913") && t.text().contains("Recherche de l’ordinateur") && t.has("[data-v=a6][disabled]"), "{}", t.text());
        t.app.away_probed("192.0.2.40".into(), 9443, Some(format!("sha256:{}", ["ab"; 32].join(":"))));
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A7), "une autre que celle annoncée");
        t.app.found[0].fingerprint = None;
        t.choose("[data-v=a1]");
        t.run(900.0);
        t.app.activate(Target::Found(0));
        t.run(900.0);
        t.choose("[data-v=a6]");
        t.app.away_probed("192.0.2.40".into(), 9443, Some(format!("sha256:{}", ["ab"; 32].join(":"))));
        t.run(900.0);
        assert!(t.c.ui.step() == Some(View::A6) && t.text().contains("ABAB"), "{}", t.text());
        t.choose("[data-v=a8]");
        t.run(900.0);
        assert!(t.c.ui.step() == Some(View::A8) && t.text().contains("Atelier") && t.has("[data-a=accesok][disabled]"), "{}", t.text());
        use kybernow_ui::appli::{Event, Key};
        for (text, tab) in [("moi", true), ("secret", false)] {
            t.c.ui.event(Event::Text(text.into()), &mut t.win, t.now);
            t.run(50.0);
            if tab { t.c.ui.event(Event::Key { key: Key::Tab, shift: false, ctrl: false, repeat: false }, &mut t.win, t.now) }
            t.run(50.0);
        }
        t.run(100.0);
        assert!(!t.text().contains("secret"), "il ne se lit pas");
        let acts = t.choose("[data-a=accesok]");
        let Some(Action::SignIn { attempt, user, password, .. }) = acts.last().cloned() else { panic!("{acts:?}") };
        assert!(user == "moi" && password == "secret");
        t.run(100.0);
        assert!(t.has("[data-a=accesok][disabled]"));
        t.app.signed_in(attempt, SignedIn::Wrong);
        t.run(100.0);
        assert!(t.text().contains("Mot de passe refusé"), "{}", t.text());
        let Some(Action::SignIn { attempt, .. }) = t.choose("[data-a=accesok]").pop() else { panic!() };
        t.app.signed_in(attempt, SignedIn::Yes(Box::new(host("192.0.2.40", "sha256:ab"))));
        t.run(900.0);
        assert_eq!(t.c.ui.step(), Some(View::A9));
    }
}
