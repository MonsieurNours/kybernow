//! Ce PC comme écran en plus d'un autre ordinateur (docs/ecran-en-plus.md) : ce que l'app retient des nouvelles de
//! chaque ordinateur et ce qu'elle doit en faire. Les appels et la session sont dans `ui/near.rs` ; rien ici n'est de
//! Windows : se teste sur le Mac.

use std::collections::{HashMap, HashSet};

use kybernow_core::i18n::Lang;
use kybernow_core::near::{Agreement, Asked, Consents, Mine, News, Place, Stage, What, Who};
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
    /// « Toujours accepter » gardé ici et là-bas : répondre oui sans rien demander.
    Accept(String, Asked),
    /// Une demande de cet appareil est acceptée : échanger son jeton.
    Open { computer: String, ask: String, ticket: String, place: Place },
    /// L'ordinateur y a mis fin.
    End(String),
    /// Une session y commence : l'écran le dit, puis se retire.
    Leave(String),
    /// L'écran attendu ne viendra pas : pourquoi, s'il y a quelque chose à en dire. La place est libre.
    Said(Option<String>),
    /// Plus personne n'attend cet écran : le dire à l'ordinateur.
    GiveBack { computer: String, ask: String },
}

/// Ce PC peut-il servir ? Un écran que personne ne regarde ne se propose pas, même avec « Toujours accepter ».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Presence {
    /// La session de Windows est verrouillée.
    pub locked: bool,
    /// L'accueil se voit : ni caché près de l'horloge, ni réduit.
    pub seen: bool,
    /// Une session, une partie ou une connexion occupe ce PC.
    pub busy: bool,
}

impl Presence {
    /// Se présenter et attendre : pendant une session aussi, pour répondre à sa place.
    pub fn watches(self) -> bool {
        !self.locked && (self.seen || self.busy)
    }

    /// Pouvoir devenir un écran.
    pub fn offers(self) -> bool {
        !self.locked && self.seen && !self.busy
    }

    /// L'écran en cours reste : `shown`, son image est là et l'accueil lui a laissé la place.
    pub fn keeps(self, shown: bool) -> bool {
        !self.locked && (shown || self.seen)
    }
}

/// Un écran s'attend au plus ce temps, même si l'ordinateur disparaît.
pub const WAITS_MS: u64 = 60_000;

/// Accepter fait de ce PC un écran ; sinon, c'est la session d'ici qu'un autre appareil veut agrandir.
pub fn opens(a: &Asked) -> bool {
    a.what == What::Screen && !a.adds
}

/// L'écran que la personne attend, de son appui jusqu'à son arrivée.
#[derive(Debug)]
struct Wait {
    computer: String,
    name: String,
    /// Le numéro de la demande ; provisoire tant que l'ordinateur ne l'a pas nommée.
    ask: String,
    named: bool,
    /// De qui on attend le oui.
    to: String,
    /// Elle finit à cette heure (ms Unix).
    until: u64,
    /// Son jeton est là : l'écran se crée, et rien ne l'interrompt ici.
    opening: bool,
}

#[derive(Debug, Default)]
pub struct Desk {
    pub request: Option<Request>,
    /// Chaque demande a sa réponse une fois, même si l'ordinateur la redit.
    answered: HashSet<String>,
    /// Les demandes dont le jeton a servi : l'ordinateur peut encore répondre à l'appel qui les a acceptées.
    spent: HashSet<String>,
    receiving: HashMap<String, HashSet<String>>,
    warned: HashSet<String>,
    /// Un seul écran attendu à la fois.
    wait: Option<Wait>,
    /// Un ordinateur déjà accepté qui demande pendant cette attente : il passe après.
    later: Option<Request>,
    turn: u64,
    /// Ce que chaque ordinateur a dit en dernier de nos demandes : sa réponse peut arriver avant leur numéro.
    told: HashMap<String, Vec<Mine>>,
    agreements: HashMap<String, Vec<Agreement>>,
}

impl Desk {
    /// Du nouveau de cet ordinateur ; rien : il ne répond plus, sa demande s'enlève.
    pub fn heard(&mut self, from: &Station, news: Option<News>, consents: &Consents, now: u64, lang: Lang) -> Vec<Todo> {
        let mut todo = Vec::new();
        let ask = news.as_ref().and_then(|n| n.ask.clone()).filter(|a| !self.answered.contains(&a.id));
        match ask {
            Some(a) if consents.covers(&from.print, &a) => {
                self.unask(&from.id);
                if !opens(&a) {
                    self.answered.insert(a.id.clone());
                    todo.push(Todo::Accept(from.id.clone(), a));
                } else if self.taken() {
                    // Déjà un écran : ce PC n'en ouvre pas un second, et l'ordinateur n'entend pas un oui pour rien.
                    self.answered.insert(a.id);
                } else if self.wait.is_some() {
                    self.later = Some(Request { from: from.clone(), until: now + a.expires_in * 1000, ask: a });
                } else {
                    todo.push(self.agrees(from, a, now));
                }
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
        // Retirée là-bas pendant qu'elle attendait son tour.
        self.later.take_if(|l| l.from.id == from.id && news.ask.as_ref().is_none_or(|a| a.id != l.ask.id));
        let at = now;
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
        self.told.insert(from.id.clone(), news.asked);
        todo.extend(self.heed(&from.id, at, lang));
        todo
    }

    /// Ce PC est déjà un écran.
    fn taken(&self) -> bool {
        self.receiving.values().any(|r| !r.is_empty())
    }

    /// Un accord gardé répond pour la personne.
    fn agrees(&mut self, from: &Station, a: Asked, now: u64) -> Todo {
        self.answered.insert(a.id.clone());
        // Avant la réponse : son jeton peut arriver le premier.
        self.prepares(from, Some(&a.id), now);
        Todo::Accept(from.id.clone(), a)
    }

    /// Ce que l'ordinateur dit de la demande attendue : un jeton ouvre, une fin se dit.
    fn heed(&mut self, computer: &str, now: u64, lang: Lang) -> Option<Todo> {
        let w = self.wait.as_mut().filter(|w| w.computer == computer && w.named && !w.opening)?;
        let m = self.told.get(computer)?.iter().find(|m| m.id == w.ask)?;
        match (m.state, &m.ticket) {
            // Une réponse après l'heure n'ouvre rien.
            (Stage::Accepted, Some(ticket)) if now <= w.until => {
                w.opening = true;
                self.spent.insert(w.ask.clone());
                Some(Todo::Open { computer: w.computer.clone(), ask: w.ask.clone(), ticket: ticket.clone(), place: m.place })
            }
            (Stage::Ended, _) => {
                let end = m.end;
                // Le nom d'alors : `to` et `to_name` désignent ce PC une fois que tous ont dit oui.
                let to = self.wait.take()?.to;
                Some(Todo::Said(end.and_then(|e| e.text(lang, &to))))
            }
            _ => None,
        }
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

    /// Un écran de `from` se prépare. Rend son numéro, provisoire sans `ask`, et la demande qu'il remplace, à rendre.
    pub fn prepares(&mut self, from: &Station, ask: Option<&str>, now: u64) -> (String, Option<(String, String)>) {
        self.turn += 1;
        let key = ask.map_or_else(|| format!("?{}", self.turn), str::to_string);
        let new = Wait { computer: from.id.clone(), name: from.name.clone(), ask: key.clone(), named: ask.is_some(), to: from.name.clone(), until: now + WAITS_MS, opening: false };
        (key, self.wait.replace(new).filter(|w| w.named).map(|w| (w.computer, w.ask)))
    }

    /// L'ordinateur `computer` répond à la préparation `key`, et nomme la demande.
    pub fn named(&mut self, key: &str, computer: &str, mine: Mine, now: u64, lang: Lang) -> Option<Todo> {
        let Some(w) = self.wait.as_mut().filter(|w| w.ask == key) else {
            // Ouverte entre-temps, par les nouvelles : il n'y a rien à rendre. Sinon, abandonnée pendant la réponse : rien
            // ne s'ouvre, et l'ordinateur le sait.
            return (!self.spent.contains(&mine.id)).then_some(Todo::GiveBack { computer: computer.to_string(), ask: mine.id });
        };
        w.named = true;
        w.ask = mine.id.clone();
        if !mine.to_name.is_empty() && mine.state == Stage::Waiting {
            w.to = mine.to_name.clone();
        }
        // Quelqu'un d'autre est en session : sa réponse vient par les nouvelles, ou y est déjà.
        if mine.state != Stage::Waiting {
            self.told.entry(computer.to_string()).or_default().retain(|m| m.id != mine.id);
            self.told.entry(computer.to_string()).or_default().push(mine);
        }
        self.heed(computer, now, lang)
    }

    /// L'ordinateur dont on attend l'écran, jusqu'à ce que la connexion se montre.
    pub fn waits_for(&self) -> Option<String> {
        self.wait.as_ref().filter(|w| !w.opening).map(|w| w.name.clone())
    }

    /// Le rang de cette attente : deux à la suite pour le même ordinateur ne se confondent pas.
    pub fn rank(&self) -> u64 {
        self.waits_for().map_or(0, |_| self.turn)
    }

    /// On attend toujours cet écran.
    pub fn awaits(&self, ask: &str) -> bool {
        self.wait.as_ref().is_some_and(|w| w.ask == ask)
    }

    /// La préparation est finie, ouverte ou ratée ; faux : elle l'était déjà.
    pub fn settle(&mut self, ask: &str) -> bool {
        self.wait.take_if(|w| w.ask == ask).is_some()
    }

    /// La place est libre : l'ordinateur accepté qui attendait son tour. `free` : ce PC peut encore servir.
    pub fn resume(&mut self, now: u64, consents: &Consents, free: bool) -> Option<Todo> {
        if self.wait.is_some() {
            return None;
        }
        let l = self.later.take()?;
        if self.taken() {
            // L'écran attendu s'est ouvert : l'autre n'aura pas ce PC, même s'il redit sa demande.
            self.answered.insert(l.ask.id);
            return None;
        }
        (free && l.until > now && consents.covers(&l.from.print, &l.ask)).then(|| self.agrees(&l.from, l.ask, now))
    }

    /// Plus personne n'est là : l'ordinateur qui passait après attendra aussi.
    pub fn nobody(&mut self) {
        self.later = None;
    }

    /// L'attente finit : « Annuler » (`late` faux), ou son heure est passée. Son ordinateur, le numéro à rendre s'il l'a
    /// donné, et de qui on attendait le oui.
    pub fn give_up(&mut self, now: u64, late: bool) -> Option<(String, Option<String>, String)> {
        let w = self.wait.take_if(|w| !w.opening && (!late || now >= w.until))?;
        Some((w.computer, w.named.then_some(w.ask), w.to))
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
        self.later.take_if(|r| !there(&r.from.id));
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

/// Qui a demandé : l'ordinateur, et l'appareil quand c'en est un.
pub fn asker(computer: &str, ask: &Asked) -> String {
    ask.from.as_ref().map_or_else(|| computer.to_string(), |f| format!("{computer} ({})", f.name))
}

/// Les empreintes qui ne sont plus à aucun ordinateur de l'app : leurs accords s'effacent.
pub fn gone(before: &[String], after: &[String]) -> Vec<String> {
    before.iter().filter(|p| !after.contains(p)).cloned().collect()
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
        Asked { id: id.into(), what: What::Screen, place: Place::Right, from: None, adds: false, known, expires_in: 60, stops: Default::default() }
    }
    fn news(ask: Option<Asked>) -> News {
        News { ask, ..serde_json::from_str(r#"{"tag":"t"}"#).unwrap() }
    }
    fn mine(id: &str, state: Stage, ticket: Option<&str>, end: Option<End>) -> Mine {
        Mine { id: id.into(), what: What::Screen, to: "moi".into(), to_name: "iPad".into(), state, place: Place::Left, end, ticket: ticket.map(str::to_string), image: None }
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
    fn deja_un_ecran_un_autre_ordinateur_accepte_n_ouvre_rien() {
        let (mut d, mut c) = (Desk::default(), Consents::default());
        let other = Station { id: "b".into(), name: "Salon".into(), print: "sha256:bb".into() };
        c.give("sha256:bb", "Salon", &asked("0", false));
        d.opened("a", "1");
        assert!(d.heard(&other, Some(news(Some(asked("2", true)))), &c, 0, Lang::Fr).is_empty());
        assert!(d.request.is_none(), "ni ouvert, ni demandé");
        d.stopped("a");
        assert!(d.heard(&other, Some(news(Some(asked("2", true)))), &c, 0, Lang::Fr).is_empty(), "l'écran fini, la vieille demande n'ouvre rien");
        assert_eq!(d.heard(&other, Some(news(Some(asked("3", true)))), &c, 0, Lang::Fr), [Todo::Accept("b".into(), asked("3", true))]);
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
        let open = |ask: &str, ticket: &str| Todo::Open { computer: "a".into(), ask: ask.into(), ticket: ticket.into(), place: Place::Left };
        // L'attente se voit dès l'appui, avant la réponse de l'ordinateur.
        let (key, before) = d.prepares(&atelier(), None, 0);
        assert!(before.is_none());
        assert_eq!(d.waits_for().as_deref(), Some("Atelier"));
        assert_eq!(d.named(&key, "a", mine("1", Stage::Accepted, Some("x"), None), 0, Lang::Fr), Some(open("1", "x")), "rien à accepter : le jeton est déjà là");
        assert!(d.waits_for().is_none() && d.awaits("1"), "la connexion se montre à sa place");
        assert!(d.settle("1") && !d.settle("1"));
        // Un autre doit dire oui.
        let (key, _) = d.prepares(&atelier(), None, 0);
        assert!(d.named(&key, "a", mine("2", Stage::Waiting, None, None), 0, Lang::Fr).is_none());
        let yes = News { asked: vec![mine("2", Stage::Accepted, Some("y"), None)], ..news(None) };
        assert_eq!(d.heard(&atelier(), Some(yes.clone()), &c, 0, Lang::Fr), [open("2", "y")]);
        assert!(d.heard(&atelier(), Some(yes), &c, 0, Lang::Fr).is_empty(), "une seule fois");
        d.settle("2");
        let (key, _) = d.prepares(&atelier(), None, 0);
        d.named(&key, "a", mine("3", Stage::Waiting, None, None), 0, Lang::Fr);
        let no = News { asked: vec![mine("3", Stage::Ended, None, Some(End::Refused))], ..news(None) };
        assert!(matches!(&d.heard(&atelier(), Some(no), &c, 0, Lang::Fr)[..], [Todo::Said(Some(t))] if t.contains("iPad")));
        assert!(d.waits_for().is_none());
    }

    #[test]
    fn la_reponse_peut_arriver_avant_le_numero_ou_apres_annuler() {
        let (mut d, c) = (Desk::default(), Consents::default());
        let (key, _) = d.prepares(&atelier(), None, 0);
        let yes = News { asked: vec![mine("1", Stage::Accepted, Some("x"), None)], ..news(None) };
        assert!(d.heard(&atelier(), Some(yes), &c, 0, Lang::Fr).is_empty(), "pas encore nommée");
        assert!(matches!(d.named(&key, "a", mine("1", Stage::Waiting, None, None), 0, Lang::Fr), Some(Todo::Open { ask, .. }) if ask == "1"));
        d.settle("1");
        // « Annuler » avant que l'ordinateur réponde : rien ne s'ouvre, et il le sait.
        let (key, _) = d.prepares(&atelier(), None, 0);
        assert_eq!(d.give_up(0, false), Some(("a".into(), None, "Atelier".into())));
        assert_eq!(d.named(&key, "a", mine("2", Stage::Accepted, Some("y"), None), 0, Lang::Fr), Some(Todo::GiveBack { computer: "a".into(), ask: "2".into() }));
    }

    #[test]
    fn un_ordinateur_accepte_passe_apres_l_ecran_attendu() {
        let salon = || Station { id: "b".into(), name: "Salon".into(), print: "sha256:bb".into() };
        let mut c = Consents::default();
        c.give("sha256:bb", "Salon", &asked("0", false));
        let accept = |id: &str| Todo::Accept("b".into(), asked(id, true));
        let start = || {
            let mut d = Desk::default();
            let (key, _) = d.prepares(&atelier(), None, 0);
            d.named(&key, "a", mine("1", Stage::Waiting, None, None), 0, Lang::Fr);
            assert!(d.heard(&salon(), Some(news(Some(asked("r", true)))), &c, 0, Lang::Fr).is_empty(), "il passe après");
            assert_eq!(d.waits_for().as_deref(), Some("Atelier"));
            assert!(d.resume(0, &c, true).is_none(), "on attend encore");
            d
        };
        // L'écran attendu ne vient pas : à lui.
        let mut d = start();
        d.give_up(0, false);
        assert_eq!(d.resume(10, &c, true), Some(accept("r")));
        assert_eq!(d.waits_for().as_deref(), Some("Salon"));
        // Il vient : l'autre n'aura pas ce PC, même s'il redit sa demande.
        let mut d = start();
        d.opened("a", "1");
        d.settle("1");
        assert!(d.resume(10, &c, true).is_none());
        d.stopped("a");
        assert!(d.heard(&salon(), Some(news(Some(asked("r", true)))), &c, 20, Lang::Fr).is_empty());
        // Son heure est passée, il l'a retirée, son accord aussi, ou plus personne n'est là : rien.
        let after = |f: &dyn Fn(&mut Desk), at: u64, c: &Consents, free: bool| {
            let mut d = start();
            f(&mut d);
            d.give_up(0, false);
            d.resume(at, c, free)
        };
        assert!(after(&|_| {}, 60_000, &c, true).is_none());
        assert!(after(&|d| drop(d.heard(&salon(), Some(news(None)), &c, 0, Lang::Fr)), 10, &c, true).is_none());
        assert!(after(&|_| {}, 10, &Consents::default(), true).is_none());
        assert!(after(&|_| {}, 10, &c, false).is_none());
        assert!(after(&|d| d.nobody(), 10, &c, true).is_none());
        // Pendant la préparation du tout premier écran, accepté d'office : pareil.
        let mut c = c.clone();
        c.give("sha256:aa", "Atelier", &asked("0", false));
        let mut d = Desk::default();
        assert_eq!(d.heard(&atelier(), Some(news(Some(asked("q", true)))), &c, 0, Lang::Fr), [Todo::Accept("a".into(), asked("q", true))]);
        d.named("q", "a", mine("q", Stage::Accepted, Some("x"), None), 0, Lang::Fr);
        assert!(d.heard(&salon(), Some(news(Some(asked("r", true)))), &c, 0, Lang::Fr).is_empty());
        assert!(d.awaits("q") && d.give_up(0, false).is_none(), "l'écran se crée : il garde la place");
        d.settle("q");
        assert_eq!(d.resume(10, &c, true), Some(accept("r")));
    }

    #[test]
    fn le_jeton_arrive_avant_la_reponse_a_accepter() {
        let (mut d, c) = (Desk::default(), Consents::default());
        d.prepares(&atelier(), Some("r"), 0);
        let yes = News { asked: vec![mine("r", Stage::Accepted, Some("x"), None)], ..news(None) };
        assert!(matches!(&d.heard(&atelier(), Some(yes), &c, 0, Lang::Fr)[..], [Todo::Open { ask, .. }] if ask == "r"));
        // La réponse à « Accepter » pendant l'ouverture, puis une fois l'écran là : il ne se rend pas.
        assert!(d.named("r", "a", mine("r", Stage::Accepted, Some("x"), None), 0, Lang::Fr).is_none());
        d.opened("a", "r");
        d.settle("r");
        assert!(d.named("r", "a", mine("r", Stage::Open, None, None), 0, Lang::Fr).is_none(), "l'écran ouvert reste");
    }

    #[test]
    fn deux_attentes_a_la_suite_se_distinguent() {
        let mut d = Desk::default();
        assert_eq!(d.rank(), 0);
        d.prepares(&atelier(), None, 0);
        let first = d.rank();
        d.prepares(&atelier(), None, 0);
        assert!(first > 0 && d.rank() > first);
    }

    #[test]
    fn repondre_oui_rend_l_ecran_qu_on_attendait() {
        let mut d = Desk::default();
        let (key, _) = d.prepares(&atelier(), None, 0);
        d.named(&key, "a", mine("1", Stage::Waiting, None, None), 0, Lang::Fr);
        assert_eq!(d.prepares(&Station { id: "b".into(), ..atelier() }, Some("r"), 0), ("r".into(), Some(("a".into(), "1".into()))));
    }

    /// La réponse telle que l'écrit la Station (`Ask::view`) : proposé pendant la session d'un autre appareil, `to` est
    /// d'abord celui qui doit dire oui, puis ce PC lui-même. Seul le numéro dit que la demande est à nous.
    #[test]
    fn propose_pendant_la_session_d_un_autre() {
        let c = Consents::default();
        let told = |v: serde_json::Value| -> News { serde_json::from_value(serde_json::json!({ "tag": "t", "ask": null, "asked": [v], "receiving": [], "watched": [], "leaving": [] })).unwrap() };
        let waiting = serde_json::json!({ "id": "n1", "what": "screen", "to": "ipad", "to_name": "iPad de Léa", "state": "waiting", "place": "right" });
        let start = || {
            let mut d = Desk::default();
            let (key, _) = d.prepares(&atelier(), None, 0);
            assert!(d.named(&key, "a", serde_json::from_value(waiting.clone()).unwrap(), 0, Lang::Fr).is_none(), "rien ne s'ouvre avant l'accord");
            assert!(d.heard(&atelier(), Some(told(waiting.clone())), &c, 1000, Lang::Fr).is_empty());
            assert!(d.waits_for().is_some());
            d
        };
        let mut d = start();
        let yes = serde_json::json!({ "id": "n1", "what": "screen", "to": "ce-pc", "to_name": "PC du salon", "state": "accepted", "place": "right", "ticket": "j" });
        assert_eq!(d.heard(&atelier(), Some(told(yes.clone())), &c, 2000, Lang::Fr), [Todo::Open { computer: "a".into(), ask: "n1".into(), ticket: "j".into(), place: Place::Right }]);
        assert!(d.waits_for().is_none() && d.heard(&atelier(), Some(told(yes)), &c, 3000, Lang::Fr).is_empty(), "une seule fois");
        // Retirée : rien à dire. Refusée : le nom de qui a refusé, même quand la réponse porte celui de ce PC.
        let ended = |end: &str, to: &str| serde_json::json!({ "id": "n1", "what": "screen", "to": "x", "to_name": to, "state": "ended", "place": "right", "end": end });
        let mut d = start();
        assert_eq!(d.heard(&atelier(), Some(told(ended("cancelled", "iPad de Léa"))), &c, 2000, Lang::Fr), [Todo::Said(None)], "la place est libre");
        assert!(d.waits_for().is_none());
        for to in ["iPad de Léa", "PC du salon"] {
            let mut d = start();
            let todo = d.heard(&atelier(), Some(told(ended("refused", to))), &c, 2000, Lang::Fr);
            assert!(matches!(&todo[..], [Todo::Said(Some(t))] if t.contains("iPad de Léa")), "{todo:?}");
            assert!(d.waits_for().is_none());
        }
        // La demande d'un autre appareil ne nous ouvre rien.
        let mut d = Desk::default();
        let other = serde_json::json!({ "id": "n2", "what": "screen", "to": "ce-pc", "to_name": "PC du salon", "state": "accepted", "place": "right", "ticket": "j" });
        assert!(d.heard(&atelier(), Some(told(other)), &c, 0, Lang::Fr).is_empty());
    }

    #[test]
    fn une_reponse_tardive_n_ouvre_rien() {
        let c = Consents::default();
        let yes = |id: &str| Some(News { asked: vec![mine(id, Stage::Accepted, Some("x"), None)], ..news(None) });
        let start = |id: &str| {
            let mut d = Desk::default();
            let (key, _) = d.prepares(&atelier(), None, 0);
            d.named(&key, "a", mine(id, Stage::Waiting, None, None), 0, Lang::Fr);
            d
        };
        let mut d = start("1");
        assert!(d.give_up(WAITS_MS - 1, true).is_none());
        // L'ordinateur a disparu : il ne dira jamais la fin.
        d.heard(&atelier(), None, &c, 5000, Lang::Fr);
        assert_eq!(d.give_up(WAITS_MS, true), Some(("a".into(), Some("1".into()), "iPad".into())));
        assert!(d.heard(&atelier(), yes("1"), &c, WAITS_MS + 1, Lang::Fr).is_empty(), "abandonnée");
        assert!(start("2").heard(&atelier(), yes("2"), &c, WAITS_MS + 1, Lang::Fr).is_empty(), "après l'heure");
        let mut d = start("3");
        assert!(d.give_up(10, false).is_some(), "annulée");
        assert!(d.heard(&atelier(), yes("3"), &c, 20, Lang::Fr).is_empty());
    }

    #[test]
    fn la_confirmation_nomme_l_appareil_et_un_compte_parti_emporte_ses_accords() {
        let who: Who = serde_json::from_value(serde_json::json!({ "id": "i", "name": "iPad de Léa", "kind": "ipad" })).unwrap();
        assert_eq!(asker("Atelier", &asked("1", false)), "Atelier");
        assert_eq!(asker("Atelier", &Asked { from: Some(who), ..asked("1", false) }), "Atelier (iPad de Léa)");
        let l = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // Encore ajouté autrement, le même ordinateur garde le sien.
        assert_eq!(gone(&l(&["a", "b", "b"]), &l(&["b"])), ["a"]);
    }

    #[test]
    fn un_ecran_que_personne_ne_regarde_ne_se_propose_pas() {
        let p = |locked, seen, busy| Presence { locked, seen, busy };
        assert!(p(false, true, false).offers() && p(false, true, false).watches());
        for hidden in [p(false, false, false), p(true, true, false), p(true, false, false)] {
            assert!(!hidden.offers() && !hidden.watches(), "{hidden:?}");
        }
        // En session, il répond pour elle sans se proposer ; verrouillé, il ne répond plus.
        assert!(p(false, false, true).watches() && !p(false, false, true).offers() && !p(false, true, true).offers());
        assert!(!p(true, false, true).watches());
        // L'image est là : l'accueil caché est normal. Avant elle, le cacher y renonce. Verrouillé : toujours fini.
        assert!(p(false, false, true).keeps(true) && p(false, true, true).keeps(false));
        assert!(!p(false, false, true).keeps(false) && !p(true, true, true).keeps(true));
    }

    #[test]
    fn un_accord_se_retire_au_bon_rang_meme_au_dela_de_seize() {
        let mut d = Desk::default();
        let all: Vec<serde_json::Value> = (0..24).map(|i| serde_json::json!({ "id": format!("n{i}"), "use": "display", "given": true, "other": { "id": format!("i{i}"), "name": "iPad" } })).collect();
        d.agreed("a", serde_json::from_value(serde_json::Value::Array(all)).unwrap());
        let lines = d.accepted(&[atelier()], &Consents::default(), Lang::Fr);
        let keys: HashSet<&str> = lines.iter().map(|l| l.key.as_str()).collect();
        assert_eq!((lines.len(), keys.len()), (24, 24), "même nom, clés distinctes");
        assert_eq!(lines.iter().find(|l| l.key == lines[19].key).unwrap().agreement.as_deref(), Some("n19"));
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
