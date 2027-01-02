//! Les appareils proches (docs/ecran-en-plus.md), tels que l'app les suit : ce que chaque ordinateur annonce, la demande à
//! montrer, les accords gardés ici, ce qui s'ouvre et ce qui finit. Commun à Linux et à LG, sans le cœur : les réponses
//! arrivent dans ses mots (`near::News`), et ce qu'il faut lui demander part en [`Ask`] (`near_core`).

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::i18n::tr;

/// Un ordinateur qui sait le faire : `during`, pendant une session ouverte sur lui aussi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Able {
    pub screen: bool,
    pub during: bool,
}

/// Un texte du cœur, avec ses noms : « un écran de {computer} » devient « un écran d'Atelier ».
pub fn word(key: &str, values: &[(&str, &str)]) -> String {
    let mut s = crate::i18n::core_text(&format!("near.{key}"), &[]);
    for (k, v) in values {
        if !crate::i18n::english() && crate::textes::elides(v) { s = s.replace(&format!("de {{{k}}}"), &format!("d’{{{k}}}")) }
    }
    crate::textes::fill(&s, values)
}

impl Request {
    /// « Toujours accepter » vaut pour cet ordinateur et pour celui qui demande : les deux se disent.
    pub fn kept(&self) -> String {
        let Some(who) = self.from.as_ref().map(Who::label).filter(|w| !w.is_empty()) else { return crate::textes::owned("link.titles.request.acquis", &self.computer_name) };
        let t = tr("Les prochaines demandes de {a} pour {n} seront acceptées", "Future requests from {a} for {n} will be accepted");
        let t = if !crate::i18n::english() && crate::textes::elides(&who) { t.replace("de {a}", "d’{a}") } else { t.to_string() };
        crate::textes::fill(&t, &[("a", &who), ("n", &self.computer_name)])
    }
    /// Ses mots : la question, ce que cela fait, qui le demande.
    pub fn words(&self) -> [String; 3] {
        let who = self.from.as_ref().map(Who::label).unwrap_or_default();
        [
            word("ask_screen", &[("computer", &self.computer_name)]),
            word(if self.right { "ask_screen_right" } else { "ask_screen_left" }, &[]),
            if who.is_empty() { word("ask_here", &[]) } else { word("ask_from", &[("from", &who)]) },
        ]
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Qui demande : son nom, et de quoi le reconnaître quand il ne suffit pas.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Who {
    pub id: String,
    pub name: String,
    pub code: String,
    pub person: String,
}

impl Who {
    fn of(v: &Value) -> Option<Who> {
        let id = text(v, "id");
        (!id.is_empty()).then(|| Who { id: id.into(), name: text(v, "name").into(), code: text(v, "code").into(), person: text(v, "person").into() })
    }
    /// « iPad », ou « iPad (Max, KQ7M-4XPA) ».
    pub fn label(&self) -> String {
        let more: Vec<&str> = [self.person.as_str(), &self.code].into_iter().filter(|s| !s.is_empty()).collect();
        if more.is_empty() { self.name.clone() } else { format!("{} ({})", self.name, more.join(", ")) }
    }
}

/// Une demande reçue.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: String,
    pub computer: String,
    pub computer_name: String,
    /// Celui qui la fait ; `None` : la personne devant l'ordinateur.
    pub from: Option<Who>,
    /// Posé à droite de l'ordinateur.
    pub right: bool,
    /// Un autre appareil veut devenir un écran pendant la session d'ici.
    pub adds: bool,
    pub seconds: u32,
}

/// La réponse de la personne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reply {
    Once,
    Always,
    No,
    Never,
}

/// Un appareil prêt à devenir un écran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub busy: bool,
}

/// Ce que cet appareil a demandé à un autre, ou pour lui-même.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mine {
    pub id: String,
    pub to: String,
    pub name: String,
    pub right: bool,
    pub state: String,
    pub end: String,
    ticket: String,
}

impl Mine {
    fn of(v: &Value) -> Option<Mine> {
        if text(v, "what") != "screen" { return None }
        let id = text(v, "id");
        (!id.is_empty()).then(|| Mine { id: id.into(), to: text(v, "to").into(), name: text(v, "to_name").into(), right: text(v, "place") != "left", state: text(v, "state").into(), end: text(v, "end").into(), ticket: text(v, "ticket").into() })
    }
    /// Ce qu'on en dit une fois finie ; rien si c'était voulu d'ici.
    pub fn ending(&self) -> Option<String> {
        let key = match self.end.as_str() {
            "" | "cancelled" => return None,
            k @ ("refused" | "expired" | "gone" | "left" | "stopped" | "session") => k,
            _ => "failed",
        };
        Some(word(key, &[("device", &self.name)]))
    }
}

/// Un accord gardé par la Station, pour les réglages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreement {
    pub id: String,
    pub computer: String,
    pub computer_name: String,
    pub from: Option<Who>,
    pub usage: String,
    pub never: bool,
}

/// L'écran en plus d'un ordinateur : son numéro chez Kyber, et sa place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extra {
    pub display: u32,
    pub right: bool,
}

/// À demander au cœur, sur un autre fil.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Un appel de `near::call_json` ; sa réponse revient par [`Center::answered`].
    Call { computer: String, call: Value, then: Then },
}

/// Ce que l'on attendait de cet appel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Then {
    /// Une réponse à une demande ; `yes` : elle peut rendre un jeton ; `kept` : ce qu'un accord gardé fera dire.
    Answered { yes: bool, turn: u32, kept: Option<String> },
    /// Cet appareil se propose. `turn` : la préparation qui l'attend ([`Center::turn`]).
    Offered { right: bool, turn: u32 },
    /// Un autre appareil a été demandé.
    Asked,
    Opened { right: bool, turn: u32 },
    Agreements,
    Nothing,
}

/// Ce que l'app fait ensuite.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Ask(Ask),
    /// Une demande est à montrer : elle frappe (docs/sons.md).
    Knock,
    /// L'écran est fait : ouvrir sa session, avec ce que le cœur a rendu.
    Open { computer: String, right: bool, opened: Value },
    /// L'ouverture a commencé sans geste d'ici (accord gardé).
    Begin { computer: String, right: bool },
    /// Un mot bref : l'ordinateur a gardé l'accord.
    Say(String),
    /// Rien ne s'est ouvert, et pourquoi.
    Problem(String),
    /// Une session commence là-bas : le dire, puis se refermer.
    Leaving(String),
    /// Cet ordinateur a mis fin à l'écran.
    End(String),
    /// Les accords d'ici ont changé : à garder.
    Keep,
}

/// Un accord d'ici : ordinateur (son empreinte), demandeur, usage.
type Given = (String, String, String);

#[derive(Clone, Debug, Default)]
pub struct Center {
    /// Les ordinateurs suivis : leur nom et leur empreinte.
    computers: BTreeMap<String, (String, String)>,
    /// La demande à montrer, une à la fois.
    pub request: Option<Request>,
    pub devices: BTreeMap<String, Vec<Device>>,
    pub asked: BTreeMap<String, Vec<Mine>>,
    pub extras: BTreeMap<String, Extra>,
    /// L'écran de cet ordinateur se prépare, jusqu'à ce que sa session s'ouvre ([`Center::opened`]).
    pub opening: Option<String>,
    /// Il s'ouvre sans geste d'ici : un accord gardé. L'ordinateur et la place.
    pub begin: Option<(String, bool)>,
    /// La place de « Ajouter un écran », gardée d'une fois à l'autre : à gauche.
    pub left: bool,
    pub agreements: BTreeMap<String, Vec<Agreement>>,
    given: Vec<(Given, Value)>,
    /// Retirés ici pendant que l'ordinateur était éteint : à lui dire quand il revient.
    dropped: Vec<Given>,
    /// Ceux à qui on l'a déjà dit, tant qu'ils sont là.
    settled: HashSet<String>,
    /// On ne sait pas si cet appareil est verrouillé : un accord gardé ne suffit plus, la question se montre.
    pub asks: bool,
    receiving: BTreeMap<String, Vec<String>>,
    /// Chaque demande a sa réponse une fois, même si l'ordinateur la redit.
    answered: HashSet<String>,
    warned: HashSet<String>,
    /// Les fins déjà dites.
    told: HashSet<String>,
    /// Chaque préparation a son numéro : la réponse d'une autre, annulée ou remplacée, n'ouvre rien et se referme.
    turn: u32,
    since: Option<Instant>,
    /// Le nom de l'ordinateur attendu, même quand on ne le suit plus.
    waits: String,
    /// La demande de cette préparation, par son numéro : la réponse de l'ordinateur le donne. Rien d'autre ne la désigne :
    /// `to` nomme toujours quelqu'un, l'appareil en session ou soi-même.
    mine: Option<String>,
    /// Toutes celles où cet appareil devenait l'écran : ce qui leur arrive ne se dit pas comme d'un autre appareil.
    own: HashSet<String>,
    /// Annulée avant que l'on sache son numéro, chez ces ordinateurs.
    loose: HashSet<String>,
    /// Les ordinateurs qui se taisent, depuis quand, et leur nom.
    silent: BTreeMap<String, (Instant, String)>,
}

/// On n'attend pas plus longtemps un ordinateur qui ne répond plus.
const PATIENCE: Duration = Duration::from_secs(60);

const MAX_GIVEN: usize = 64;

impl Center {
    /// Les accords gardés par l'app.
    pub fn with_given(kept: &Value) -> Center {
        let given = kept["given"].as_array().into_iter().flatten().filter_map(|c| Some(((c["computer"].as_str()?.into(), text(&c["from"], "id").into(), text(c, "use").into()), c.clone()))).collect();
        let dropped = kept["dropped"].as_array().into_iter().flatten().filter_map(|d| serde_json::from_value(d.clone()).ok()).collect();
        Center { given, dropped, ..Center::default() }
    }
    pub fn given(&self) -> Value {
        json!({ "given": self.given.iter().map(|g| &g.1).collect::<Vec<_>>(), "dropped": self.dropped })
    }
    /// Les ordinateurs de l'app, par leur empreinte : ceux que l'on a retirés perdent leurs accords.
    pub fn known(&mut self, prints: &HashSet<&str>) -> Vec<Do> {
        let before = self.given.len() + self.dropped.len();
        self.given.retain(|g| prints.contains(g.0.0.as_str()));
        self.dropped.retain(|d| prints.contains(d.0.as_str()));
        if self.given.len() + self.dropped.len() == before { Vec::new() } else { vec![Do::Keep] }
    }
    /// Un ordinateur revenu : lui dire les accords retirés pendant qu'il était éteint.
    pub fn owed(&mut self) -> Vec<Do> {
        self.settled.retain(|id| self.computers.contains_key(id));
        let l: Vec<String> = self.computers.iter().filter(|c| !self.settled.contains(c.0) && self.dropped.iter().any(|d| d.0 == c.1.1)).map(|c| c.0.clone()).collect();
        l.into_iter().map(|id| {
            self.settled.insert(id.clone());
            self.call(&id, json!({ "call": "agreements" }), Then::Agreements)
        }).collect()
    }

    /// Les ordinateurs à suivre : identifiant, nom, empreinte.
    pub fn follow(&mut self, l: impl IntoIterator<Item = (String, String, String)>) {
        let before = std::mem::replace(&mut self.computers, l.into_iter().map(|(id, n, f)| (id, (n, f))).collect());
        let keep = &self.computers;
        for (id, c) in before.into_iter().filter(|c| !keep.contains_key(&c.0)) { self.silent.entry(id).or_insert((Instant::now(), c.0)); }
        self.devices.retain(|k, _| keep.contains_key(k));
        self.agreements.retain(|k, _| keep.contains_key(k));
        if self.request.as_ref().is_some_and(|r| !keep.contains_key(&r.computer)) { self.request = None }
    }
    pub fn follows(&self, id: &str) -> bool {
        self.computers.contains_key(id)
    }
    fn name(&self, id: &str) -> String {
        self.computers.get(id).map(|c| c.0.clone()).unwrap_or_default()
    }

    /// Ce qu'un ordinateur annonce ; `None` : il se tait.
    pub fn heard(&mut self, id: &str, news: Option<&Value>) -> Vec<Do> {
        let mut out = Vec::new();
        let Some((name, print)) = self.computers.get(id).cloned() else { return out };
        let Some(news) = news else {
            self.devices.remove(id);
            self.silent.entry(id.into()).or_insert((Instant::now(), name));
            if self.request.as_ref().is_some_and(|r| r.computer == id) { self.request = None }
            return out;
        };
        self.silent.remove(id);
        let strings = |k: &str| -> Vec<String> { news[k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect() };
        if let Some(l) = news["devices"].as_array() {
            self.devices.insert(id.into(), l.iter().filter(|d| d["can"].as_array().is_some_and(|c| c.iter().any(|w| w == "screen"))).filter_map(|d| {
                let w = Who::of(d)?;
                Some(Device { id: w.id.clone(), name: w.label(), kind: text(d, "kind").into(), busy: d["busy"].as_bool().unwrap_or(false) })
            }).collect());
        }
        let mine: Vec<Mine> = news["asked"].as_array().into_iter().flatten().filter_map(Mine::of).collect();
        // La fin d'une demande faite à un autre se dit une fois.
        let ended: Vec<&Mine> = mine.iter().filter(|m| m.state == "ended" && self.elsewhere(id, m)).collect();
        for m in ended {
            let known = self.asked.get(id).is_some_and(|l| l.iter().any(|o| o.id == m.id && o.state != "ended"));
            if known && self.told.insert(m.id.clone()) && let Some(t) = m.ending() { out.push(Do::Problem(t)) }
        }
        self.asked.insert(id.into(), mine);
        match news["extra"]["display"].as_u64() {
            Some(d) => { self.extras.insert(id.into(), Extra { display: d as u32, right: text(&news["extra"], "place") != "left" }); }
            None => { self.extras.remove(id); }
        }
        let now = strings("receiving");
        if self.receiving.get(id).is_some_and(|l| !l.is_empty() && !l.iter().any(|x| now.contains(x))) { out.push(Do::End(id.into())) }
        for l in strings("leaving") {
            if now.contains(&l) && self.warned.insert(l) { out.push(Do::Leaving(id.into())) }
        }
        self.receiving.insert(id.into(), now);
        let ask = &news["ask"];
        let key = text(ask, "id").to_string();
        // Ce que l'app ne sait pas encore faire ne se montre pas : la demande s'éteint seule.
        if !key.is_empty() && text(ask, "what") == "screen" && !self.answered.contains(&key) {
            let r = Request { id: key.clone(), computer: id.into(), computer_name: name, from: Who::of(&ask["from"]), right: text(ask, "place") != "left", adds: ask["adds"].as_bool().unwrap_or(false), seconds: ask["expires_in"].as_u64().unwrap_or(60).clamp(1, 60) as u32 };
            let covered = !self.asks && ask["known"].as_bool().unwrap_or(false) && !print.is_empty() && self.given.iter().any(|g| g.0 == self.paper(&print, &r));
            if covered {
                self.answered.insert(key);
                if !r.adds { out.push(Do::Begin { computer: id.into(), right: r.right }); self.start(id); self.begin = Some((id.into(), r.right)) }
                out.push(self.reply(&r, Reply::Always));
            } else if self.request.as_ref().is_none_or(|o| o.computer == id) {
                if self.request.as_ref().is_none_or(|o| o.id != r.id) { self.request = Some(r); out.push(Do::Knock) }
            }
        } else if self.request.as_ref().is_some_and(|r| r.computer == id) {
            self.request = None;
        }
        out
    }

    fn start(&mut self, id: &str) {
        (self.opening, self.begin, self.since) = (Some(id.into()), None, Some(Instant::now()));
        self.turn += 1;
        self.waits = self.name(id);
        self.mine = None;
    }
    /// La session de l'écran a pris la suite.
    pub fn opened(&mut self) {
        (self.opening, self.begin, self.since, self.mine) = (None, None, None, None);
    }
    /// Le numéro de la préparation en cours.
    pub fn turn(&self) -> u32 {
        self.turn
    }
    /// Cette demande est faite à un autre appareil. Tant qu'une proposition d'ici n'a pas son numéro, on ne le sait pas.
    fn elsewhere(&self, computer: &str, m: &Mine) -> bool {
        !self.own.contains(&m.id) && self.opening.as_deref() != Some(computer) && !self.loose.contains(computer)
    }
    /// Cette réponse est celle de la préparation en cours.
    fn awaits(&self, computer: &str, turn: u32) -> bool {
        self.turn == turn && self.opening.as_deref() == Some(computer)
    }

    /// Avec le temps : un ordinateur disparu pendant l'attente ne la retient pas au-delà de [`PATIENCE`].
    pub fn tick(&mut self, now: Instant) -> Vec<Do> {
        let past = |t: Instant| now.saturating_duration_since(t) >= PATIENCE;
        let gone = |n: &str| Do::Problem(crate::textes::fill(tr("{n} ne répond plus.", "{n} isn't responding anymore."), &[("n", n)]));
        let mut out = Vec::new();
        if let Some(c) = self.opening.clone() && self.silent.contains_key(&c) && self.since.is_some_and(past) {
            self.turn += 1;
            self.opened();
            out.push(gone(&self.waits));
        }
        // La demande d'un autre, acceptée ici : elle n'est dans les nouvelles qu'avec son jeton. Refusée par l'appareil en
        // session, rien ne le dit ; l'ordinateur ne l'attend pas plus longtemps.
        if let Some(c) = self.opening.clone() && self.since.is_some_and(past) && self.mine.as_ref().is_some_and(|id| !self.asked.get(&c).is_some_and(|l| l.iter().any(|m| m.id == *id))) {
            self.turn += 1;
            self.opened();
            out.push(Do::Problem(word("failed", &[("device", &self.waits)])));
        }
        let lost: Vec<(String, String)> = self.silent.iter().filter(|s| past(s.1.0)).map(|s| (s.0.clone(), s.1.1.clone())).collect();
        for (c, name) in lost {
            self.silent.remove(&c);
            if self.current(&c).is_some_and(|m| m.state == "waiting") { out.push(gone(&name)) }
            self.asked.remove(&c);
        }
        out
    }
    fn paper(&self, print: &str, r: &Request) -> Given {
        (print.into(), r.from.as_ref().map_or(String::new(), |f| f.id.clone()), if r.adds { "adds" } else { "display" }.into())
    }
    fn call(&self, computer: &str, call: Value, then: Then) -> Do {
        Do::Ask(Ask::Call { computer: computer.into(), call, then })
    }
    fn reply(&self, r: &Request, a: Reply) -> Do {
        let word = match a { Reply::Once => "once", Reply::Always => "always", Reply::No => "no", Reply::Never => "never" };
        self.call(&r.computer, json!({ "call": "answer", "ask": r.id, "reply": word }), Then::Answered { yes: !r.adds && matches!(a, Reply::Once | Reply::Always), turn: self.turn, kept: None })
    }

    /// La personne répond à la demande `id`, celle qu'elle a lue : une autre arrivée à cet instant reste à montrer.
    pub fn answer(&mut self, id: &str, a: Reply) -> Vec<Do> {
        let Some(r) = self.request.take_if(|r| r.id == id) else { return Vec::new() };
        self.answered.insert(r.id.clone());
        let mut out = Vec::new();
        if a == Reply::Always && let Some((name, print)) = self.computers.get(&r.computer).filter(|c| !c.1.is_empty()).cloned() {
            let p = self.paper(&print, &r);
            self.given.retain(|g| g.0 != p);
            self.dropped.retain(|d| *d != p);
            if self.given.len() >= MAX_GIVEN { self.given.remove(0); }
            let from = r.from.as_ref().map_or(Value::Null, |f| json!({ "id": f.id, "name": f.name }));
            self.given.push((p.clone(), json!({ "computer": print, "computer_name": name, "from": from, "use": p.2 })));
            out.push(Do::Keep);
        }
        if !r.adds && matches!(a, Reply::Once | Reply::Always) { self.start(&r.computer) }
        let mut d = self.reply(&r, a);
        if let Do::Ask(Ask::Call { then: Then::Answered { kept, .. }, .. }) = &mut d && a == Reply::Always { *kept = Some(r.kept()) }
        out.push(d);
        out
    }

    /// « Utiliser cet appareil comme écran ».
    pub fn offer(&mut self, computer: &str, right: bool) -> Vec<Do> {
        self.start(computer);
        vec![self.call(computer, json!({ "call": "ask", "what": "screen", "place": side(right) }), Then::Offered { right, turn: self.turn })]
    }
    /// « Ajouter un écran », depuis une session.
    pub fn ask(&mut self, computer: &str, device: &str, right: bool) -> Vec<Do> {
        vec![self.call(computer, json!({ "call": "ask", "to": device, "what": "screen", "place": side(right) }), Then::Asked)]
    }
    /// L'attente, ou l'écran, demandé à un autre appareil.
    pub fn current(&self, computer: &str) -> Option<&Mine> {
        self.asked.get(computer)?.iter().rev().find(|m| m.state != "ended" && self.elsewhere(computer, m))
    }
    pub fn stop(&mut self, computer: &str) -> Vec<Do> {
        let Some(m) = self.current(computer).cloned() else { return Vec::new() };
        self.told.insert(m.id.clone());
        vec![self.call(computer, json!({ "call": "stop", "ask": m.id }), Then::Nothing)]
    }
    /// La personne n'attend plus l'ouverture.
    pub fn drop_opening(&mut self) -> Vec<Do> {
        let Some(c) = self.opening.take() else { return Vec::new() };
        (self.begin, self.since) = (None, None);
        self.turn += 1;
        // Son numéro est connu : elle s'arrête tout de suite. Sinon, à la réponse qui le donne.
        let Some(id) = self.mine.take() else {
            self.loose.insert(c);
            return Vec::new();
        };
        vec![self.call(&c, json!({ "call": "stop", "ask": id }), Then::Nothing)]
    }

    /// La réponse du cœur à un appel (`{"code": 0, "value": …}`).
    pub fn answered(&mut self, computer: &str, then: Then, reply: &Value) -> Vec<Do> {
        let value = &reply["value"];
        if reply["code"] != 0 {
            let turn = match then { Then::Answered { yes: true, turn, .. } | Then::Offered { turn, .. } | Then::Opened { turn, .. } => Some(turn), _ => None };
            let lost = turn.is_some_and(|t| !self.awaits(computer, t));
            if lost { self.loose.remove(computer); }
            if turn.is_some() && !lost { self.opened() }
            let silent = lost || matches!(then, Then::Nothing | Then::Agreements | Then::Answered { yes: false, .. });
            if silent { return Vec::new() }
            let said = if text(reply, "kind") == "locked" { word("locked", &[("computer", &self.name(computer))]) } else { text(reply, "error").to_string() };
            return vec![Do::Problem(said)];
        }
        match then {
            Then::Answered { yes: true, turn, .. } | Then::Offered { turn, .. } => {
                let m = Mine::of(value).unwrap_or_default();
                let (right, kept) = match then { Then::Offered { right, .. } => (right, None), Then::Answered { kept, .. } => (m.right, kept), _ => (m.right, None) };
                let mut out: Vec<Do> = kept.map(Do::Say).into_iter().collect();
                self.own.insert(m.id.clone());
                if !self.awaits(computer, turn) { self.loose.remove(computer); return if m.id.is_empty() { Vec::new() } else { vec![self.call(computer, json!({ "call": "stop", "ask": m.id }), Then::Nothing)] } }
                self.mine = Some(m.id.clone());
                if !m.ticket.is_empty() { out.push(self.open(computer, &m, right)); return out }
                // Quelqu'un d'autre est en session : il répond d'abord, et le jeton arrive avec les nouvelles.
                // Ce qu'elles ont déjà dit de cette demande attendait son numéro.
                if m.state == "waiting" {
                    out.extend(self.granted());
                    return out;
                }
                self.opened();
                out.extend(m.ending().map(Do::Problem));
                out
            }
            Then::Opened { right, turn } => {
                if !self.awaits(computer, turn) {
                    self.loose.remove(computer);
                    return vec![self.call(computer, json!({ "call": "stop", "ask": text(value, "near") }), Then::Nothing)];
                }
                vec![Do::Open { computer: computer.into(), right, opened: value.clone() }]
            }
            Then::Asked => {
                if let Some(m) = Mine::of(value) {
                    let l = self.asked.entry(computer.into()).or_default();
                    if !l.iter().any(|o| o.id == m.id) { l.push(m) }
                }
                Vec::new()
            }
            Then::Agreements => {
                let name = self.name(computer);
                let l: Vec<Agreement> = value.as_array().into_iter().flatten().filter(|a| a["given"].as_bool().unwrap_or(false) && matches!(text(a, "use"), "display" | "adds")).map(|a| Agreement { id: text(a, "id").into(), computer: computer.into(), computer_name: name.clone(), from: Who::of(&a["other"]), usage: text(a, "use").into(), never: a["never"].as_bool().unwrap_or(false) }).collect();
                let print = self.computers.get(computer).map(|c| c.1.clone()).unwrap_or_default();
                let (owed, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.dropped).into_iter().partition(|d| d.0 == print);
                self.dropped = rest;
                let (gone, l): (Vec<Agreement>, Vec<Agreement>) = l.into_iter().partition(|a| !a.never && owed.contains(&a.paper(&print)));
                self.agreements.insert(computer.into(), l);
                if owed.is_empty() { return Vec::new() }
                let mut out: Vec<Do> = gone.iter().map(|a| self.call(computer, json!({ "call": "drop", "agreement": a.id }), Then::Nothing)).collect();
                out.push(Do::Keep);
                out
            }
            Then::Answered { kept, .. } => kept.map(Do::Say).into_iter().collect(),
            Then::Nothing => Vec::new(),
        }
    }
    fn open(&mut self, computer: &str, m: &Mine, right: bool) -> Do {
        self.answered.insert(format!("jeton:{}", m.id));
        self.call(computer, json!({ "call": "open", "ticket": m.ticket }), Then::Opened { right, turn: self.turn })
    }
    /// L'appareil en session a accepté : le jeton est dans les nouvelles.
    pub fn granted(&mut self) -> Vec<Do> {
        let Some(c) = self.opening.clone() else { return Vec::new() };
        let Some(m) = self.mine.as_ref().and_then(|id| self.asked.get(&c)?.iter().find(|m| m.id == *id)).cloned() else { return Vec::new() };
        if m.state == "ended" {
            if !self.told.insert(m.id.clone()) { return Vec::new() }
            self.opened();
            return m.ending().map(Do::Problem).into_iter().collect();
        }
        if m.ticket.is_empty() || self.answered.contains(&format!("jeton:{}", m.id)) { return Vec::new() }
        vec![self.open(&c, &m, m.right)]
    }

    /// Relire les accords de chaque ordinateur, pour les réglages.
    pub fn read_agreements(&self) -> Vec<Do> {
        self.computers.keys().map(|c| self.call(c, json!({ "call": "agreements" }), Then::Agreements)).collect()
    }
    /// « Retirer » un accord, chez la Station et ici. Éteinte, elle l'apprend à son retour.
    pub fn revoke(&mut self, id: &str) -> Vec<Do> {
        if let Some(i) = self.given.iter().position(|g| here(&g.0) == id) {
            self.dropped.push(self.given.remove(i).0);
            self.settled.clear();
            return vec![Do::Keep];
        }
        let Some(a) = self.agreements.values().flatten().find(|a| a.id == id).cloned() else { return Vec::new() };
        if let Some(l) = self.agreements.get_mut(&a.computer) { l.retain(|x| x.id != id) }
        let print = self.computers.get(&a.computer).map(|c| c.1.clone()).unwrap_or_default();
        let p = a.paper(&print);
        self.given.retain(|g| g.0 != p);
        vec![Do::Keep, self.call(&a.computer, json!({ "call": "drop", "agreement": a.id }), Then::Nothing)]
    }
    /// Les lignes des réglages : identifiant, nom, détail.
    pub fn accepted(&self) -> Vec<(String, String, String)> {
        let mut l: Vec<(String, String, String)> = self.agreements.values().flatten().map(|a| {
            let detail = if a.never { word("accepted_never", &[("computer", &a.computer_name)]) } else if a.from.is_none() { word("accepted_here", &[]) } else { word("accepted_from", &[("computer", &a.computer_name)]) };
            (a.id.clone(), a.from.as_ref().map_or_else(|| a.computer_name.clone(), Who::label), detail)
        }).collect();
        // Ceux d'un ordinateur éteint, ou qui n'a pas encore répondu : ce que l'app en garde.
        for (g, v) in &self.given {
            if self.computers.iter().any(|c| c.1.1 == g.0 && self.agreements.contains_key(c.0)) { continue }
            let (computer, who) = (text(v, "computer_name"), text(&v["from"], "name"));
            l.push((here(g), if who.is_empty() { computer } else { who }.to_string(), if who.is_empty() { word("accepted_here", &[]) } else { word("accepted_from", &[("computer", computer)]) }));
        }
        l
    }
}

/// Le nom d'un accord que seule l'app garde encore.
fn here(g: &Given) -> String {
    format!("ici:{}:{}:{}", g.0, g.1, g.2)
}

impl Agreement {
    fn paper(&self, print: &str) -> Given {
        (print.into(), self.from.as_ref().map_or(String::new(), |f| f.id.clone()), self.usage.clone())
    }
}

/// « Appareils acceptés », une ligne chacun, dans les réglages de l'app. Aucun : rien ne se montre.
pub fn rows(c: &Center) -> Vec<crate::vues::reglages::Row> {
    c.accepted().into_iter().map(|(id, name, detail)| crate::vues::reglages::Row::action(line(&id)).values(vec![word("accepted_drop", &[])]).named(name, detail)).collect()
}
/// La clé de la ligne porte l'accord lui-même : une liste qui change entre-temps n'en retire pas un autre. Chaque clé ne se
/// garde qu'une fois.
fn line(id: &str) -> &'static str {
    static KEYS: std::sync::Mutex<BTreeMap<String, &'static str>> = std::sync::Mutex::new(BTreeMap::new());
    KEYS.lock().unwrap_or_else(|e| e.into_inner()).entry(id.into()).or_insert_with(|| Box::leak(format!("accord:{id}").into_boxed_str()))
}
/// L'accord de cette ligne.
pub fn of_row(c: &Center, key: &str) -> Option<String> {
    let id = key.strip_prefix("accord:")?;
    c.accepted().into_iter().find(|a| a.0 == id).map(|a| a.0)
}

/// Ce que le panneau de l'ordinateur montre : ses écrans, l'appareil ajouté ou demandé, ceux que l'on peut choisir.
pub fn fill(c: &Center, computer: &str, able: Able, size: (u32, u32), screens: usize, m: &mut crate::vues::session::Computer) {
    use crate::vues::session::Apparatus;
    let kind = |k: &str| match k { "phone" => "phone", "tablet" => "tablet", "tv" => "tv", _ => "laptop" };
    if !able.during { return }
    m.adds = true;
    if m.displays.is_empty() { m.displays = (0..screens.max(1)).map(|i| if i == 0 { size } else { (0, 0) }).collect() }
    let known = c.devices.get(computer);
    m.devices = known.into_iter().flatten().map(|d| Apparatus { id: d.id.clone(), name: d.name.clone(), kind: kind(&d.kind), busy: d.busy }).collect();
    m.added_left = c.left;
    if let Some(a) = c.current(computer) {
        let seen = known.into_iter().flatten().find(|d| d.id == a.to).map_or("laptop", |d| kind(&d.kind));
        m.added = Some((Apparatus { id: a.to.clone(), name: a.name.clone(), kind: seen, busy: false }, a.state == "waiting"));
        m.added_left = !a.right;
    } else if let Some(x) = c.extras.get(computer) {
        // Venu d'ailleurs (l'icône de la Station, l'appareil lui-même) : il se voit, sans nom.
        m.added = Some((Apparatus { id: String::new(), name: crate::textes::txv("session.displays.display", &[("n", &(m.displays.len() + 1).to_string())]), kind: "laptop", busy: false }, false));
        m.added_left = !x.right;
    }
}

fn side(right: bool) -> &'static str {
    if right { "right" } else { "left" }
}

/// Le mot d'une demande arrivée en session, son détail et son nom (« Accepter », « Refuser »).
pub fn adds(r: &Request) -> (String, String, [&'static str; 2]) {
    let who = r.from.as_ref().map(Who::label).unwrap_or_default();
    (word("adds_title", &[("device", &who)]), word("adds_text", &[("computer", &r.computer_name)]), [tr("Accepter", "Accept"), tr("Refuser", "Decline")])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn center() -> Center {
        let mut c = Center::default();
        c.follow([("a".into(), "Atelier".into(), "sha".into())]);
        c
    }
    fn ask(known: bool, place: &str) -> Value {
        json!({ "tag": "1", "ask": { "id": "q1", "what": "screen", "place": place, "from": { "id": "k", "name": "iPad", "code": "KQ7M-4XPA", "person": "Max" }, "known": known, "expires_in": 42 } })
    }
    /// Une demande telle que la Station la montre (`Ask::view`, server/admin/src/near.rs) : `to` nomme toujours quelqu'un.
    fn view(id: &str, to: &str, state: &str, more: Value) -> Value {
        let mut v = json!({ "id": id, "what": "screen", "to": to, "to_name": if to == "moi" { "Ce PC" } else { "iPad" }, "state": state, "place": "left" });
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        v
    }
    fn ok(value: Value) -> Value {
        json!({ "code": 0, "value": value })
    }
    fn said(l: &[Do]) -> Vec<&str> {
        l.iter().filter_map(|d| if let Do::Problem(t) = d { Some(t.as_str()) } else { None }).collect()
    }
    fn called(d: &Do) -> (&Value, &Then) {
        let Do::Ask(Ask::Call { call, then, .. }) = d else { panic!("{d:?}") };
        (call, then)
    }

    #[test]
    fn une_demande_se_montre_une_fois_puis_ouvre() {
        let mut c = center();
        assert_eq!(c.heard("a", Some(&ask(false, "left"))), [Do::Knock]);
        assert!(c.heard("a", Some(&ask(false, "left"))).is_empty(), "redite, elle ne frappe plus");
        let r = c.request.clone().unwrap();
        assert_eq!((r.right, r.seconds, r.from.unwrap().label()), (false, 42, "iPad (Max, KQ7M-4XPA)".into()));
        let out = c.answer("q1", Reply::Once);
        assert_eq!((called(&out[0]).0["reply"].as_str(), out.len(), c.opening.as_deref()), (Some("once"), 1, Some("a")));
        // Le jeton est échangé une fois, puis l'écran s'ouvre du côté demandé.
        let out = c.answered("a", Then::Answered { yes: true, turn: c.turn, kept: None }, &ok(view("q1", "moi", "accepted", json!({ "ticket": "t" }))));
        assert_eq!(called(&out[0]), (&json!({ "call": "open", "ticket": "t" }), &Then::Opened { right: false, turn: c.turn }));
        let out = c.answered("a", Then::Opened { right: false, turn: c.turn }, &json!({ "code": 0, "value": { "near": "n" } }));
        assert!(matches!(&out[0], Do::Open { right: false, .. }) && c.opening.is_some());
        c.opened();
        assert!(c.opening.is_none());
        assert!(c.heard("a", Some(&ask(false, "left"))).is_empty() && c.request.is_none(), "déjà répondue");
    }

    #[test]
    fn un_accord_garde_ne_sert_que_si_la_station_le_garde_aussi() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        assert_eq!(c.answer("q1", Reply::Always)[0], Do::Keep);
        let mut again = Center::with_given(&c.given());
        again.follow([("a".into(), "Atelier".into(), "sha".into())]);
        assert_eq!(again.heard("a", Some(&ask(false, "right"))), [Do::Knock], "la Station ne l'a plus");
        let mut again = Center::with_given(&c.given());
        again.follow([("a".into(), "Atelier".into(), "sha".into())]);
        let out = again.heard("a", Some(&ask(true, "right")));
        assert!(matches!(out[0], Do::Begin { right: true, .. }) && called(&out[1]).0["reply"] == "always" && again.request.is_none());
        // Ordinateur réinstallé : une autre empreinte, la question revient.
        let mut other = Center::with_given(&c.given());
        other.follow([("a".into(), "Atelier".into(), "autre".into())]);
        assert_eq!(other.heard("a", Some(&ask(true, "right"))), [Do::Knock]);
    }

    #[test]
    fn annuler_pendant_l_ouverture_n_ouvre_rien() {
        let mut c = center();
        let out = c.offer("a", true);
        let (ask, then) = (called(&out[0]).0.clone(), called(&out[0]).1.clone());
        assert_eq!(ask, json!({ "call": "ask", "what": "screen", "place": "right" }));
        assert!(c.drop_opening().is_empty());
        let yes = ok(view("q", "moi", "accepted", json!({ "ticket": "t" })));
        assert_eq!(called(&c.answered("a", then, &yes)[0]).0, &json!({ "call": "stop", "ask": "q" }));
        // Trop tard pour la demande : l'écran tout juste fait se retire.
        c.offer("a", true);
        let then = Then::Opened { right: true, turn: c.turn };
        c.drop_opening();
        assert_eq!(called(&c.answered("a", then, &json!({ "code": 0, "value": { "near": "n" } }))[0]).0, &json!({ "call": "stop", "ask": "n" }));
    }

    /// Abandonné pour un autre : sa réponse, bonne ou mauvaise, ne change rien à celui que l'on attend.
    #[test]
    fn la_reponse_tardive_d_un_ordinateur_abandonne() {
        let mut c = center();
        c.follow([("a".into(), "Atelier".into(), "sha".into()), ("b".into(), "Bureau".into(), "autre".into())]);
        let first = called(&c.offer("a", true)[0]).1.clone();
        c.drop_opening();
        let second = called(&c.offer("b", false)[0]).1.clone();
        let yes = ok(view("q", "moi", "accepted", json!({ "ticket": "t" })));
        assert_eq!(called(&c.answered("a", first.clone(), &yes)[0]).0, &json!({ "call": "stop", "ask": "q" }));
        assert!(c.answered("a", first, &json!({ "code": 1, "error": "x" })).is_empty() && c.opening.as_deref() == Some("b"));
        assert_eq!(called(&c.answered("b", second, &yes)[0]).0["call"], "open");
    }

    /// L'ordinateur disparaît pendant l'attente : soixante secondes, pas plus.
    #[test]
    fn un_ordinateur_disparu_ne_retient_pas() {
        for unfollowed in [false, true] {
            let mut c = center();
            c.offer("a", true);
            let at = |s: u64| Instant::now() + Duration::from_secs(s);
            assert!(c.tick(at(70)).is_empty(), "il parle encore : c'est lui qui dit la fin");
            if unfollowed { c.follow([]) } else { c.heard("a", None); }
            assert!(c.tick(at(50)).is_empty() && c.opening.is_some());
            assert!(matches!(&c.tick(at(61))[0], Do::Problem(t) if t.contains("Atelier")) && c.opening.is_none());
            assert!(c.tick(at(200)).is_empty());
        }
        // Un appareil demandé pendant une session : pareil.
        let mut c = center();
        c.answered("a", Then::Asked, &ok(view("q", "k", "waiting", json!({}))));
        c.heard("a", None);
        assert!(matches!(&c.tick(Instant::now() + Duration::from_secs(61))[0], Do::Problem(_)) && c.current("a").is_none());
    }

    /// La réponse vaut pour la demande lue : une autre, arrivée à cet instant, attend la sienne.
    #[test]
    fn la_reponse_ne_vaut_que_pour_sa_demande() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "left")));
        let mut other = ask(false, "left");
        other["ask"]["id"] = json!("q2");
        c.heard("a", Some(&other));
        assert!(c.answer("q1", Reply::Always).is_empty() && c.opening.is_none() && c.request.as_ref().unwrap().id == "q2");
        assert!(!c.answer("q2", Reply::Once).is_empty());
    }

    /// Sans savoir si l'appareil est verrouillé, un accord gardé ne répond pas à la place de la personne.
    #[test]
    fn dans_le_doute_la_question_se_montre() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        c.answer("q1", Reply::Always);
        let mut again = Center::with_given(&c.given());
        again.follow([("a".into(), "Atelier".into(), "sha".into())]);
        again.asks = true;
        assert!(again.heard("a", Some(&ask(true, "right"))) == [Do::Knock] && again.opening.is_none());
    }

    /// Éteint, ses accords se voient et se retirent ; il l'apprend à son retour. Retiré de l'app, il n'en reste rien.
    #[test]
    fn les_accords_d_un_ordinateur_eteint_ou_retire() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        c.answer("q1", Reply::Always);
        let kept = c.given();
        c.follow([]);
        let l = c.accepted();
        assert!(l.len() == 1 && l[0].1 == "iPad" && l[0].2.contains("Atelier"), "{l:?}");
        assert_eq!(c.revoke(&l[0].0), [Do::Keep]);
        assert!(c.accepted().is_empty() && c.owed().is_empty());
        let mut c = Center::with_given(&c.given());
        c.follow([("a".into(), "Atelier".into(), "sha".into())]);
        assert_eq!((called(&c.owed()[0]).0, c.owed().len()), (&json!({ "call": "agreements" }), 0));
        let listed = json!({ "code": 0, "value": [{ "id": "g", "use": "display", "given": true, "other": { "id": "k", "name": "iPad" } }] });
        let out = c.answered("a", Then::Agreements, &listed);
        assert!(called(&out[0]).0 == &json!({ "call": "drop", "agreement": "g" }) && out[1] == Do::Keep && c.accepted().is_empty());
        assert!(c.given()["dropped"].as_array().unwrap().is_empty());
        // Retiré de l'app.
        let mut c = Center::with_given(&kept);
        assert!(c.known(&HashSet::from(["sha"])).is_empty());
        assert!(c.known(&HashSet::new()) == [Do::Keep] && c.accepted().is_empty());
    }

    /// « Les prochaines demandes… » : une fois la réponse arrivée, avec les deux noms.
    #[test]
    fn un_accord_se_dit_une_fois_garde() {
        for (who, said) in [(true, "d’iPad (Max, KQ7M-4XPA) pour Atelier"), (false, "d’Atelier seront")] {
            for kept in [true, false] {
                let mut c = center();
                let mut a = ask(false, "right");
                if !who { a["ask"]["from"] = Value::Null }
                c.heard("a", Some(&a));
                let out = c.answer("q1", Reply::Always);
                assert!(!out.iter().any(|d| matches!(d, Do::Say(_))));
                let then = called(out.last().unwrap()).1.clone();
                let reply = if kept { ok(view("q1", "moi", "accepted", json!({ "ticket": "t" }))) } else { json!({ "code": 1, "error": "x" }) };
                let out = c.answered("a", then, &reply);
                assert_eq!(out.iter().any(|d| matches!(d, Do::Say(t) if t.contains(said))), kept, "{out:?}");
            }
        }
    }

    #[test]
    fn chaque_accord_a_sa_ligne() {
        let mut c = center();
        let l: Vec<Value> = (0..40).map(|i| json!({ "id": format!("g{i}"), "use": "display", "given": true, "other": { "id": format!("k{i}"), "name": format!("Appareil {i}") } })).collect();
        c.answered("a", Then::Agreements, &json!({ "code": 0, "value": l }));
        let keys: HashSet<&str> = rows(&c).iter().map(|r| r.key).collect();
        assert!(keys.len() == 40 && of_row(&c, "accord:g31").as_deref() == Some("g31"));
        c.revoke("g3");
        assert!(of_row(&c, "accord:g3").is_none() && of_row(&c, "accord:g31").as_deref() == Some("g31"));
    }

    /// Cet appareil se propose pendant la session d'un iPad : l'iPad répond d'abord.
    fn offered() -> (Center, Then) {
        let mut c = center();
        let then = called(&c.offer("a", false)[0]).1.clone();
        (c, then)
    }

    #[test]
    fn accepte_pendant_la_session_d_un_autre() {
        let (mut c, then) = offered();
        assert!(c.answered("a", then, &ok(view("q", "k", "waiting", json!({})))).is_empty() && c.opening.is_some());
        // Une autre demande, à un autre appareil, ne compte pas.
        c.heard("a", Some(&json!({ "asked": [view("autre", "k", "accepted", json!({ "ticket": "x" }))] })));
        assert!(c.granted().is_empty());
        c.heard("a", Some(&json!({ "asked": [view("q", "k", "accepted", json!({ "ticket": "t" }))] })));
        assert_eq!(called(&c.granted()[0]), (&json!({ "call": "open", "ticket": "t" }), &Then::Opened { right: false, turn: c.turn }));
        assert!(c.granted().is_empty(), "une seule fois");
        // Ouvert, puis fini : rien ne se dit comme d'un autre appareil.
        c.opened();
        assert!(c.current("a").is_none());
        assert!(said(&c.heard("a", Some(&json!({ "asked": [view("q", "k", "ended", json!({ "end": "left" }))] })))).is_empty());
    }

    /// Les nouvelles vont plus vite que la réponse : le jeton attend son numéro, et n'est pas rendu.
    #[test]
    fn un_jeton_en_avance_attend_la_reponse() {
        let (mut c, then) = offered();
        let l = c.heard("a", Some(&json!({ "asked": [view("q", "k", "accepted", json!({ "ticket": "t" }))] })));
        assert!(l.is_empty() && c.granted().is_empty() && c.current("a").is_none(), "{l:?}");
        let out = c.answered("a", then, &ok(view("q", "k", "waiting", json!({}))));
        assert_eq!(out.iter().map(|d| called(d).0["call"].as_str().unwrap()).collect::<Vec<_>>(), ["open"]);
    }

    #[test]
    fn annule_pendant_la_session_d_un_autre() {
        let (mut c, then) = offered();
        c.answered("a", then, &ok(view("q", "k", "waiting", json!({}))));
        c.heard("a", Some(&json!({ "asked": [view("autre", "k", "waiting", json!({})), view("q", "k", "waiting", json!({}))] })));
        assert_eq!(called(&c.drop_opening()[0]).0, &json!({ "call": "stop", "ask": "q" }));
        assert!(said(&c.heard("a", Some(&json!({ "asked": [view("q", "k", "ended", json!({ "end": "cancelled" }))] })))).is_empty());
        // Avant la réponse : rien d'autre ne s'arrête, et la demande s'arrête dès que l'on sait son numéro.
        let (mut c, then) = offered();
        c.heard("a", Some(&json!({ "asked": [view("q", "k", "waiting", json!({}))] })));
        assert!(c.drop_opening().is_empty() && c.current("a").is_none());
        assert_eq!(called(&c.answered("a", then, &ok(view("q", "k", "waiting", json!({}))))[0]).0, &json!({ "call": "stop", "ask": "q" }));
    }

    #[test]
    fn refuse_pendant_la_session_d_un_autre() {
        let no = json!({ "asked": [view("q", "k", "ended", json!({ "end": "refused" }))] });
        // Après la réponse, ou avant elle : dit une fois, et l'attente finit.
        for early in [false, true] {
            let (mut c, then) = offered();
            let mut out = Vec::new();
            if early { c.heard("a", Some(&json!({ "asked": [view("q", "k", "waiting", json!({}))] }))); out.extend(c.heard("a", Some(&no))); out.extend(c.granted()) }
            assert!(out.is_empty());
            out.extend(c.answered("a", then, &ok(view("q", "k", "waiting", json!({})))));
            for _ in 0..2 { out.extend(c.heard("a", Some(&no))); out.extend(c.granted()) }
            assert!(said(&out).len() == 1 && said(&out)[0].contains("iPad") && c.opening.is_none(), "{early} : {out:?}");
        }
    }

    /// Personne en session : l'accord est immédiat, et `to` est cet appareil.
    #[test]
    fn seul_l_ecran_s_ouvre_tout_de_suite() {
        let (mut c, then) = offered();
        let out = c.answered("a", then, &ok(view("q", "moi", "accepted", json!({ "ticket": "t" }))));
        assert_eq!(called(&out[0]).0["call"], "open");
        c.opened();
        for state in ["open", "ended"] {
            let l = c.heard("a", Some(&json!({ "asked": [view("q", "moi", state, if state == "ended" { json!({ "end": "left" }) } else { json!({}) })] })));
            assert!(said(&l).is_empty() && c.current("a").is_none(), "cet appareil n'est pas un autre");
        }
    }

    /// La demande d'un autre, acceptée ici, attend aussi l'appareil en session : elle n'est dans les nouvelles qu'acceptée.
    #[test]
    fn une_demande_recue_attend_l_appareil_en_session() {
        for yes in [true, false] {
            let mut c = center();
            c.heard("a", Some(&ask(false, "left")));
            let then = called(&c.answer("q1", Reply::Once)[0]).1.clone();
            assert!(c.answered("a", then, &ok(view("q1", "moi", "waiting", json!({})))).is_empty());
            c.heard("a", Some(&json!({ "asked": if yes { json!([view("q1", "moi", "accepted", json!({ "ticket": "t" }))]) } else { json!([]) } })));
            if yes { assert_eq!(called(&c.granted()[0]).0["call"], "open"); continue }
            assert!(c.tick(Instant::now() + Duration::from_secs(50)).is_empty() && c.opening.is_some());
            assert!(said(&c.tick(Instant::now() + Duration::from_secs(61))).len() == 1 && c.opening.is_none(), "refusée là-bas, l'attente ne dure pas");
        }
    }

    #[test]
    fn la_fin_et_le_depart_annonce() {
        let mut c = center();
        c.heard("a", Some(&json!({ "receiving": ["n"] })));
        assert_eq!(c.heard("a", Some(&json!({ "receiving": ["n"], "leaving": ["n"] }))), [Do::Leaving("a".into())]);
        assert!(c.heard("a", Some(&json!({ "receiving": ["n"], "leaving": ["n"] }))).is_empty());
        // Un silence n'est pas une fin.
        assert!(c.heard("a", None).is_empty());
        assert_eq!(c.heard("a", Some(&json!({ "receiving": [] }))), [Do::End("a".into())]);
    }

    #[test]
    fn un_mot_inconnu_ou_une_fonction_pas_encore_la_ne_montrent_rien() {
        let mut c = center();
        assert!(c.heard("a", Some(&json!({ "ask": { "id": "z", "what": "session" } }))).is_empty() && c.request.is_none());
        assert!(c.heard("b", Some(&ask(false, "right"))).is_empty(), "un ordinateur que l'on ne suit pas");
    }

    #[test]
    fn verrouille_se_dit_avec_le_nom() {
        let mut c = center();
        c.offer("a", true);
        let out = c.answered("a", Then::Offered { right: true, turn: c.turn }, &json!({ "code": 1, "kind": "locked", "error": "…" }));
        assert!(matches!(&out[0], Do::Problem(t) if t.contains("Atelier")) && c.opening.is_none());
    }

    #[test]
    fn un_accord_se_retire_des_deux_cotes() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        c.answer("q1", Reply::Always);
        c.answered("a", Then::Agreements, &json!({ "code": 0, "value": [{ "id": "g", "use": "display", "given": true, "other": { "id": "k", "name": "iPad" } }, { "id": "h", "use": "display", "given": false }] }));
        assert_eq!(c.accepted().iter().map(|a| a.1.as_str()).collect::<Vec<_>>(), ["iPad"]);
        let out = c.revoke("g");
        assert!(out[0] == Do::Keep && called(&out[1]).0["call"] == "drop" && c.given()["given"].as_array().unwrap().is_empty() && c.accepted().is_empty());
    }
}
