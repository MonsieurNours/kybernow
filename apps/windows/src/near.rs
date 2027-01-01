//! Ce PC comme écran en plus d'un autre ordinateur (docs/ecran-en-plus.md) : ce que l'app retient des nouvelles de
//! chaque ordinateur et ce qu'elle doit en faire. Les appels et la session sont dans `ui/near.rs` ; rien ici n'est de
//! Windows : se teste sur le Mac.

use std::collections::{HashMap, HashSet};

use kybernow_core::i18n::Lang;
use kybernow_core::near::{Agreement, Asked, Consents, News, Place, Stage, What, Who};
use serde::Serialize;

/// Un ordinateur à qui l'app se présente.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Station {
    pub id: String,
    pub name: String,
    /// L'empreinte d'Admin : un accord ne vaut que pour elle.
    pub print: String,
}

/// La demande à montrer, une à la fois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub from: Station,
    pub ask: Asked,
    /// Sans réponse à cette heure (ms Unix), elle expire.
    pub until: u64,
}

/// Ce que les nouvelles d'un ordinateur demandent de faire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Todo {
    /// « Toujours accepter » gardé ici et là-bas : répondre oui sans rien montrer.
    Accept(String, Asked),
    /// Une demande de cet appareil est acceptée : échanger son jeton.
    Open { computer: String, ask: String, ticket: String, place: Place },
    /// L'ordinateur y a mis fin.
    End(String),
    /// Une session y commence : l'écran le dit, puis se retire.
    Leave(String),
    /// Une demande de cet appareil a fini sans s'ouvrir : pourquoi.
    Said(String),
}

#[derive(Debug, Default)]
pub struct Desk {
    pub request: Option<Request>,
    /// Chaque demande a sa réponse une fois, même si l'ordinateur la redit.
    answered: HashSet<String>,
    receiving: HashMap<String, HashSet<String>>,
    warned: HashSet<String>,
    /// Les demandes de cet appareil qui attendent une réponse.
    waiting: HashSet<String>,
    agreements: HashMap<String, Vec<Agreement>>,
}

impl Desk {
    /// Du nouveau de cet ordinateur ; rien : il ne répond plus, sa demande s'enlève.
    pub fn heard(&mut self, from: &Station, news: Option<News>, consents: &Consents, now: u64, lang: Lang) -> Vec<Todo> {
        let mut todo = Vec::new();
        let ask = news.as_ref().and_then(|n| n.ask.clone()).filter(|a| !self.answered.contains(&a.id));
        match ask {
            Some(a) if consents.covers(&from.print, &a) => {
                self.answered.insert(a.id.clone());
                self.unask(&from.id);
                todo.push(Todo::Accept(from.id.clone(), a));
            }
            Some(a) => {
                let free = self.request.as_ref().is_none_or(|r| r.from.id == from.id);
                let same = self.request.as_ref().is_some_and(|r| r.ask.id == a.id);
                if free && !same {
                    self.request = Some(Request { from: from.clone(), until: now + a.expires_in * 1000, ask: a });
                }
            }
            None => self.unask(&from.id),
        }
        // Un ordinateur qui se tait un instant ne fait pas disparaître ce qui est en cours.
        let Some(news) = news else { return todo };
        let now: HashSet<String> = news.receiving.iter().cloned().collect();
        let before = self.receiving.insert(from.id.clone(), now.clone()).unwrap_or_default();
        if !before.is_empty() && before.is_disjoint(&now) {
            todo.push(Todo::End(from.id.clone()));
        }
        let leaving: Vec<String> = news.leaving.iter().filter(|a| now.contains(*a) && !self.warned.contains(*a)).cloned().collect();
        if !leaving.is_empty() {
            self.warned.extend(leaving);
            todo.push(Todo::Leave(from.id.clone()));
        }
        for m in &news.asked {
            match (m.state, &m.ticket) {
                (Stage::Accepted, Some(ticket)) if self.answered.insert(m.id.clone()) => {
                    self.waiting.remove(&m.id);
                    todo.push(Todo::Open { computer: from.id.clone(), ask: m.id.clone(), ticket: ticket.clone(), place: m.place });
                }
                (Stage::Ended, _) if self.waiting.remove(&m.id) => todo.extend(m.end.and_then(|e| e.text(lang, &m.to_name)).map(Todo::Said)),
                _ => {}
            }
        }
        todo
    }

    fn unask(&mut self, computer: &str) {
        self.request.take_if(|r| r.from.id == computer);
    }

    /// La personne répond à la demande `id` : elle ne se remontre plus. Rien si une autre a pris sa place.
    pub fn answer(&mut self, id: &str) -> Option<Request> {
        let r = self.request.take_if(|r| r.ask.id == id)?;
        self.answered.insert(r.ask.id.clone());
        Some(r)
    }

    /// Cet appareil s'est proposé : vrai si c'est à l'appelant d'échanger le jeton, déjà là.
    pub fn asked(&mut self, id: &str, ticket: bool) -> bool {
        if ticket {
            return self.answered.insert(id.to_string());
        }
        self.waiting.insert(id.to_string());
        false
    }

    /// L'écran de cet ordinateur est en place.
    pub fn opened(&mut self, computer: &str, ask: &str) {
        self.receiving.entry(computer.to_string()).or_default().insert(ask.to_string());
    }

    /// La personne arrête : la suite n'est plus une fin venue de l'ordinateur.
    pub fn stopped(&mut self, computer: &str) {
        self.receiving.remove(computer);
    }

    /// Ces ordinateurs seulement : ce que l'app montrait des autres s'enlève.
    pub fn keep(&mut self, computers: &[Station]) {
        let there = |id: &str| computers.iter().any(|c| c.id == id);
        self.request.take_if(|r| !there(&r.from.id));
        self.agreements.retain(|id, _| there(id));
    }

    /// Ce que la Station `computer` garde, relu.
    pub fn agreed(&mut self, computer: &str, list: Vec<Agreement>) {
        self.agreements.insert(computer.to_string(), list.into_iter().filter(|a| a.given).collect());
    }

    /// « Appareils acceptés » : ce que garde chaque Station qui répond, et ce que l'app garde pour les autres.
    pub fn accepted(&self, computers: &[Station], consents: &Consents, lang: Lang) -> Vec<Line> {
        let mut out = Vec::new();
        let mut read = HashSet::new();
        for c in computers {
            let Some(list) = self.agreements.get(&c.id) else { continue };
            read.insert(c.print.as_str());
            out.extend(list.iter().map(|a| Line::new(c, a.other.as_ref(), &a.use_, a.never, Some(&a.id), lang)));
        }
        for g in consents.list().iter().filter(|g| !read.contains(g.computer.as_str())) {
            let c = Station { id: String::new(), name: g.computer_name.clone(), print: g.computer.clone() };
            out.push(Line::new(&c, g.from.as_ref(), &g.use_, false, None, lang));
        }
        out
    }
}

/// Un accord, dans les réglages de l'app.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Line {
    pub key: String,
    pub name: String,
    pub detail: String,
    /// La personne devant l'ordinateur, pas un autre appareil.
    pub here: bool,
    #[serde(skip)]
    pub computer: String,
    #[serde(skip)]
    pub print: String,
    #[serde(skip)]
    pub from: Option<Who>,
    #[serde(skip)]
    pub use_: String,
    #[serde(skip)]
    pub agreement: Option<String>,
}

impl Line {
    fn new(c: &Station, from: Option<&Who>, use_: &str, never: bool, agreement: Option<&str>, lang: Lang) -> Self {
        let detail = match (never, from) {
            (true, _) => kybernow_core::i18n::tr(lang, "near.accepted_never", &[("computer", &c.name)]),
            (false, None) => kybernow_core::i18n::tr(lang, "near.accepted_here", &[]),
            (false, Some(_)) => kybernow_core::i18n::tr(lang, "near.accepted_from", &[("computer", &c.name)]),
        };
        Self {
            key: format!("{}|{}|{use_}", c.print, from.map(|f| f.id.as_str()).unwrap_or_default()),
            name: from.map_or_else(|| c.name.clone(), |f| f.name.clone()),
            detail,
            here: from.is_none(),
            computer: c.id.clone(),
            print: c.print.clone(),
            from: from.cloned(),
            use_: use_.to_string(),
            agreement: agreement.map(str::to_string),
        }
    }
}

/// La demande telle que la page la montre : textes du cœur.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AskView {
    pub id: String,
    pub computer: String,
    pub name: String,
    /// `screen` : l'écran et sa place ; sinon, l'image qui passe d'un appareil à l'autre.
    pub screen: bool,
    pub place: Place,
    pub title: String,
    pub text: String,
    pub origin: String,
    pub until: u64,
    /// Un autre appareil veut devenir un écran pendant la session ouverte ici : la question se pose sur son image.
    pub adds: bool,
    pub never: String,
}

impl AskView {
    pub fn new(r: &Request, lang: Lang) -> Self {
        let [title, text, origin] = r.ask.words(lang, &r.from.name);
        Self {
            id: r.ask.id.clone(),
            computer: r.from.id.clone(),
            name: r.from.name.clone(),
            screen: r.ask.what == What::Screen,
            place: r.ask.place,
            title,
            text,
            origin,
            until: r.until,
            adds: r.ask.adds,
            never: kybernow_core::i18n::tr(lang, "near.never", &[]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kybernow_core::near::{End, Mine};

    fn atelier() -> Station {
        Station { id: "a".into(), name: "Atelier".into(), print: "sha256:aa".into() }
    }
    fn asked(id: &str, known: bool) -> Asked {
        Asked { id: id.into(), what: What::Screen, place: Place::Right, from: None, adds: false, known, expires_in: 60 }
    }
    fn news(ask: Option<Asked>) -> News {
        News { ask, ..serde_json::from_str(r#"{"tag":"t"}"#).unwrap() }
    }
    fn mine(id: &str, state: Stage, ticket: Option<&str>, end: Option<End>) -> Mine {
        Mine { id: id.into(), what: What::Screen, to: "moi".into(), to_name: "iPad".into(), state, place: Place::Left, end, ticket: ticket.map(str::to_string) }
    }

    #[test]
    fn une_demande_se_montre_une_fois_et_garde_son_heure() {
        let (mut d, c) = (Desk::default(), Consents::default());
        assert!(d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 1000, Lang::Fr).is_empty());
        assert_eq!(d.request.as_ref().unwrap().until, 61_000);
        // L'ordinateur la redit : son délai ne repart pas.
        d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 9000, Lang::Fr);
        assert_eq!(d.request.as_ref().unwrap().until, 61_000);
        // Un autre ordinateur attend son tour.
        let other = Station { id: "b".into(), ..atelier() };
        d.heard(&other, Some(news(Some(asked("2", false)))), &c, 9000, Lang::Fr);
        assert_eq!(d.request.as_ref().unwrap().ask.id, "1");
        assert!(d.answer("2").is_none(), "pas celle qui est à l'écran");
        assert_eq!(d.answer("1").unwrap().from.name, "Atelier");
        d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 9000, Lang::Fr);
        assert!(d.request.is_none(), "déjà répondu");
    }

    #[test]
    fn toujours_accepter_passe_sans_question_si_les_deux_le_gardent() {
        let (mut d, mut c) = (Desk::default(), Consents::default());
        c.give("sha256:aa", "Atelier", &asked("0", false));
        assert!(d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 0, Lang::Fr).is_empty());
        assert!(d.request.is_some(), "la Station ne le garde plus : on demande");
        assert_eq!(d.heard(&atelier(), Some(news(Some(asked("2", true)))), &c, 0, Lang::Fr), [Todo::Accept("a".into(), asked("2", true))]);
        assert!(d.request.is_none());
        assert!(d.heard(&atelier(), Some(news(Some(asked("2", true)))), &c, 0, Lang::Fr).is_empty(), "une seule réponse");
    }

    #[test]
    fn la_demande_s_en_va_avec_son_ordinateur() {
        let (mut d, c) = (Desk::default(), Consents::default());
        d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 0, Lang::Fr);
        d.heard(&atelier(), None, &c, 0, Lang::Fr);
        assert!(d.request.is_none());
        d.heard(&atelier(), Some(news(Some(asked("1", false)))), &c, 0, Lang::Fr);
        d.keep(&[]);
        assert!(d.request.is_none());
    }

    #[test]
    fn la_fin_et_le_retrait_se_disent_une_fois() {
        let (mut d, c) = (Desk::default(), Consents::default());
        d.opened("a", "1");
        let with = |receiving: &[&str], leaving: &[&str]| News { receiving: receiving.iter().map(|x| x.to_string()).collect(), leaving: leaving.iter().map(|x| x.to_string()).collect(), ..news(None) };
        assert!(d.heard(&atelier(), Some(with(&["1"], &[])), &c, 0, Lang::Fr).is_empty());
        assert_eq!(d.heard(&atelier(), Some(with(&["1"], &["1"])), &c, 0, Lang::Fr), [Todo::Leave("a".into())]);
        assert!(d.heard(&atelier(), Some(with(&["1"], &["1"])), &c, 0, Lang::Fr).is_empty());
        assert!(d.heard(&atelier(), None, &c, 0, Lang::Fr).is_empty(), "un silence n'est pas une fin");
        assert_eq!(d.heard(&atelier(), Some(with(&[], &[])), &c, 0, Lang::Fr), [Todo::End("a".into())]);
        d.opened("a", "2");
        d.stopped("a");
        assert!(d.heard(&atelier(), Some(with(&[], &[])), &c, 0, Lang::Fr).is_empty(), "arrêté ici");
    }

    #[test]
    fn se_proposer_attend_puis_ouvre_ou_dit_pourquoi() {
        let (mut d, c) = (Desk::default(), Consents::default());
        assert!(d.asked("1", true), "rien à accepter : le jeton est déjà là");
        assert!(!d.asked("2", false) && !d.asked("3", false));
        let n = News { asked: vec![mine("1", Stage::Accepted, Some("x"), None), mine("2", Stage::Accepted, Some("y"), None), mine("3", Stage::Ended, None, Some(End::Refused))], ..news(None) };
        let todo = d.heard(&atelier(), Some(n.clone()), &c, 0, Lang::Fr);
        assert_eq!(todo[0], Todo::Open { computer: "a".into(), ask: "2".into(), ticket: "y".into(), place: Place::Left });
        assert!(matches!(&todo[1], Todo::Said(t) if t.contains("iPad")) && todo.len() == 2);
        assert!(d.heard(&atelier(), Some(n), &c, 0, Lang::Fr).is_empty());
    }

    #[test]
    fn les_accords_lus_passent_avant_ceux_de_l_app() {
        let (mut d, mut c) = (Desk::default(), Consents::default());
        c.give("sha256:aa", "Atelier", &asked("0", false));
        let here = [atelier()];
        let lines = d.accepted(&here, &c, Lang::Fr);
        assert_eq!((lines.len(), lines[0].name.as_str(), lines[0].agreement.as_deref(), lines[0].here), (1, "Atelier", None, true));
        d.agreed("a", serde_json::from_str(r#"[{"id":"9","use":"display","given":true,"never":true,"other":{"id":"i","name":"iPad"}},{"id":"8","use":"display","given":false}]"#).unwrap());
        let lines = d.accepted(&here, &c, Lang::Fr);
        assert_eq!((lines.len(), lines[0].name.as_str(), lines[0].agreement.as_deref()), (1, "iPad", Some("9")));
        assert!(lines[0].detail.contains("toujours refusé"));
    }
}
