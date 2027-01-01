//! Les appareils proches (docs/ecran-en-plus.md), tels que l'app les suit : ce que chaque ordinateur annonce, la demande à
//! montrer, les accords gardés ici, ce qui s'ouvre et ce qui finit. Commun à Linux et à LG, sans le cœur : les réponses
//! arrivent dans ses mots (`near::News`), et ce qu'il faut lui demander part en [`Ask`] (`near_core`).

use std::collections::{BTreeMap, HashSet};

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
    /// Une réponse à une demande ; `yes` : elle peut rendre un jeton.
    Answered { yes: bool },
    /// Cet appareil se propose.
    Offered { right: bool },
    /// Un autre appareil a été demandé.
    Asked,
    Opened { right: bool },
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
    receiving: BTreeMap<String, Vec<String>>,
    /// Chaque demande a sa réponse une fois, même si l'ordinateur la redit.
    answered: HashSet<String>,
    warned: HashSet<String>,
    /// Les fins déjà dites.
    told: HashSet<String>,
    /// La proposition en cours a été annulée : ce qui arrive se referme.
    dropped: bool,
}

const MAX_GIVEN: usize = 64;

impl Center {
    /// Les accords gardés par l'app.
    pub fn with_given(kept: &Value) -> Center {
        let given = kept["given"].as_array().into_iter().flatten().filter_map(|c| Some(((c["computer"].as_str()?.into(), text(&c["from"], "id").into(), text(c, "use").into()), c.clone()))).collect();
        Center { given, ..Center::default() }
    }
    pub fn given(&self) -> Value {
        json!({ "given": self.given.iter().map(|g| &g.1).collect::<Vec<_>>() })
    }

    /// Les ordinateurs à suivre : identifiant, nom, empreinte.
    pub fn follow(&mut self, l: impl IntoIterator<Item = (String, String, String)>) {
        self.computers = l.into_iter().map(|(id, n, f)| (id, (n, f))).collect();
        let keep = &self.computers;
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
            if self.request.as_ref().is_some_and(|r| r.computer == id) { self.request = None }
            return out;
        };
        let strings = |k: &str| -> Vec<String> { news[k].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect() };
        if let Some(l) = news["devices"].as_array() {
            self.devices.insert(id.into(), l.iter().filter(|d| d["can"].as_array().is_some_and(|c| c.iter().any(|w| w == "screen"))).filter_map(|d| {
                let w = Who::of(d)?;
                Some(Device { id: w.id.clone(), name: w.label(), kind: text(d, "kind").into(), busy: d["busy"].as_bool().unwrap_or(false) })
            }).collect());
        }
        let mine: Vec<Mine> = news["asked"].as_array().into_iter().flatten().filter_map(Mine::of).collect();
        // La fin d'une demande faite à un autre se dit une fois.
        for m in mine.iter().filter(|m| m.state == "ended" && !m.to.is_empty()) {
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
            let covered = ask["known"].as_bool().unwrap_or(false) && !print.is_empty() && self.given.iter().any(|g| g.0 == self.paper(&print, &r));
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
        (self.opening, self.begin, self.dropped) = (Some(id.into()), None, false);
    }
    /// La session de l'écran a pris la suite.
    pub fn opened(&mut self) {
        (self.opening, self.begin) = (None, None);
    }
    fn paper(&self, print: &str, r: &Request) -> Given {
        (print.into(), r.from.as_ref().map_or(String::new(), |f| f.id.clone()), if r.adds { "adds" } else { "display" }.into())
    }
    fn call(&self, computer: &str, call: Value, then: Then) -> Do {
        Do::Ask(Ask::Call { computer: computer.into(), call, then })
    }
    fn reply(&self, r: &Request, a: Reply) -> Do {
        let word = match a { Reply::Once => "once", Reply::Always => "always", Reply::No => "no", Reply::Never => "never" };
        self.call(&r.computer, json!({ "call": "answer", "ask": r.id, "reply": word }), Then::Answered { yes: !r.adds && matches!(a, Reply::Once | Reply::Always) })
    }

    /// La personne répond à la demande montrée.
    pub fn answer(&mut self, a: Reply) -> Vec<Do> {
        let Some(r) = self.request.take() else { return Vec::new() };
        self.answered.insert(r.id.clone());
        let mut out = Vec::new();
        if a == Reply::Always && let Some((name, print)) = self.computers.get(&r.computer).filter(|c| !c.1.is_empty()).cloned() {
            let p = self.paper(&print, &r);
            self.given.retain(|g| g.0 != p);
            if self.given.len() >= MAX_GIVEN { self.given.remove(0); }
            let from = r.from.as_ref().map_or(Value::Null, |f| json!({ "id": f.id, "name": f.name }));
            self.given.push((p.clone(), json!({ "computer": print, "computer_name": name, "from": from, "use": p.2 })));
            out.push(Do::Keep);
        }
        if !r.adds && matches!(a, Reply::Once | Reply::Always) { self.start(&r.computer) }
        out.push(self.reply(&r, a));
        out
    }

    /// « Utiliser cet appareil comme écran ».
    pub fn offer(&mut self, computer: &str, right: bool) -> Vec<Do> {
        self.start(computer);
        vec![self.call(computer, json!({ "call": "ask", "what": "screen", "place": side(right) }), Then::Offered { right })]
    }
    /// « Ajouter un écran », depuis une session.
    pub fn ask(&mut self, computer: &str, device: &str, right: bool) -> Vec<Do> {
        vec![self.call(computer, json!({ "call": "ask", "to": device, "what": "screen", "place": side(right) }), Then::Asked)]
    }
    /// L'attente, ou l'écran, demandé à un autre appareil.
    pub fn current(&self, computer: &str) -> Option<&Mine> {
        self.asked.get(computer)?.iter().rev().find(|m| !m.to.is_empty() && m.state != "ended")
    }
    pub fn stop(&mut self, computer: &str) -> Vec<Do> {
        let Some(m) = self.current(computer).cloned() else { return Vec::new() };
        self.told.insert(m.id.clone());
        vec![self.call(computer, json!({ "call": "stop", "ask": m.id }), Then::Nothing)]
    }
    /// La personne n'attend plus l'ouverture.
    pub fn drop_opening(&mut self) -> Vec<Do> {
        let Some(c) = self.opening.take() else { return Vec::new() };
        (self.begin, self.dropped) = (None, true);
        // Déjà connue de l'ordinateur, la demande s'y arrête ; sinon, à sa réponse.
        let id = self.asked.get(&c).and_then(|l| l.iter().rev().find(|m| m.to.is_empty() && m.state != "ended")).map(|m| m.id.clone());
        id.map(|id| self.call(&c, json!({ "call": "stop", "ask": id }), Then::Nothing)).into_iter().collect()
    }

    /// La réponse du cœur à un appel (`{"code": 0, "value": …}`).
    pub fn answered(&mut self, computer: &str, then: Then, reply: &Value) -> Vec<Do> {
        let value = &reply["value"];
        if reply["code"] != 0 {
            let waited = matches!(then, Then::Answered { yes: true } | Then::Offered { .. } | Then::Opened { .. });
            if waited { self.opened() }
            let silent = self.dropped && waited || matches!(then, Then::Nothing | Then::Agreements | Then::Answered { yes: false });
            if silent { return Vec::new() }
            let said = if text(reply, "kind") == "locked" { word("locked", &[("computer", &self.name(computer))]) } else { text(reply, "error").to_string() };
            return vec![Do::Problem(said)];
        }
        match then {
            Then::Answered { yes: true } | Then::Offered { .. } => {
                let m = Mine::of(value).unwrap_or_default();
                let right = match then { Then::Offered { right } => right, _ => m.right };
                if self.dropped { return if m.id.is_empty() { Vec::new() } else { vec![self.call(computer, json!({ "call": "stop", "ask": m.id }), Then::Nothing)] } }
                if !m.ticket.is_empty() { return vec![self.open(computer, &m, right)] }
                // Quelqu'un d'autre est en session : il répond d'abord, et le jeton arrive avec les nouvelles.
                if m.state == "waiting" { return Vec::new() }
                self.opened();
                m.ending().map(Do::Problem).into_iter().collect()
            }
            Then::Opened { right } => {
                if self.dropped { return vec![self.call(computer, json!({ "call": "stop", "ask": text(value, "near") }), Then::Nothing)] }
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
                let l = value.as_array().into_iter().flatten().filter(|a| a["given"].as_bool().unwrap_or(false) && matches!(text(a, "use"), "display" | "adds")).map(|a| Agreement { id: text(a, "id").into(), computer: computer.into(), computer_name: name.clone(), from: Who::of(&a["other"]), usage: text(a, "use").into(), never: a["never"].as_bool().unwrap_or(false) }).collect();
                self.agreements.insert(computer.into(), l);
                Vec::new()
            }
            Then::Answered { yes: false } | Then::Nothing => Vec::new(),
        }
    }
    fn open(&mut self, computer: &str, m: &Mine, right: bool) -> Do {
        self.answered.insert(format!("jeton:{}", m.id));
        self.call(computer, json!({ "call": "open", "ticket": m.ticket }), Then::Opened { right })
    }
    /// L'appareil en session a accepté : le jeton est dans les nouvelles.
    pub fn granted(&mut self) -> Vec<Do> {
        let Some(c) = self.opening.clone() else { return Vec::new() };
        let Some(m) = self.asked.get(&c).and_then(|l| l.iter().rev().find(|m| m.to.is_empty())).cloned() else { return Vec::new() };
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
    /// « Retirer » un accord, chez la Station et ici.
    pub fn revoke(&mut self, id: &str) -> Vec<Do> {
        let Some(a) = self.agreements.values().flatten().find(|a| a.id == id).cloned() else { return Vec::new() };
        if let Some(l) = self.agreements.get_mut(&a.computer) { l.retain(|x| x.id != id) }
        let print = self.computers.get(&a.computer).map(|c| c.1.clone()).unwrap_or_default();
        let from = a.from.as_ref().map_or("", |f| &f.id);
        self.given.retain(|g| !(g.0.0 == print && g.0.1 == from && g.0.2 == a.usage));
        vec![Do::Keep, self.call(&a.computer, json!({ "call": "drop", "agreement": a.id }), Then::Nothing)]
    }
    /// Les lignes des réglages : identifiant, nom, détail.
    pub fn accepted(&self) -> Vec<(String, String, String)> {
        self.agreements.values().flatten().map(|a| {
            let detail = if a.never { word("accepted_never", &[("computer", &a.computer_name)]) } else if a.from.is_none() { word("accepted_here", &[]) } else { word("accepted_from", &[("computer", &a.computer_name)]) };
            (a.id.clone(), a.from.as_ref().map_or_else(|| a.computer_name.clone(), Who::label), detail)
        }).collect()
    }
}

/// « Appareils acceptés », une ligne chacun, dans les réglages de l'app. Aucun : rien ne se montre.
pub fn rows(c: &Center) -> Vec<crate::vues::reglages::Row> {
    c.accepted().into_iter().enumerate().map(|(i, (_, name, detail))| crate::vues::reglages::Row::action(line(i)).values(vec![word("accepted_drop", &[])]).named(name, detail)).collect()
}
fn line(i: usize) -> &'static str {
    const KEYS: [&str; 16] = ["accord:0", "accord:1", "accord:2", "accord:3", "accord:4", "accord:5", "accord:6", "accord:7", "accord:8", "accord:9", "accord:10", "accord:11", "accord:12", "accord:13", "accord:14", "accord:15"];
    KEYS[i.min(KEYS.len() - 1)]
}
/// L'accord de cette ligne.
pub fn of_row(c: &Center, key: &str) -> Option<String> {
    let i: usize = key.strip_prefix("accord:")?.parse().ok()?;
    c.accepted().into_iter().nth(i).map(|a| a.0)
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
        let out = c.answer(Reply::Once);
        assert_eq!((called(&out[0]).0["reply"].as_str(), out.len(), c.opening.as_deref()), (Some("once"), 1, Some("a")));
        // Le jeton est échangé une fois, puis l'écran s'ouvre du côté demandé.
        let out = c.answered("a", Then::Answered { yes: true }, &json!({ "code": 0, "value": { "id": "q1", "what": "screen", "place": "left", "state": "accepted", "ticket": "t" } }));
        assert_eq!(called(&out[0]), (&json!({ "call": "open", "ticket": "t" }), &Then::Opened { right: false }));
        let out = c.answered("a", Then::Opened { right: false }, &json!({ "code": 0, "value": { "near": "n" } }));
        assert!(matches!(&out[0], Do::Open { right: false, .. }) && c.opening.is_some());
        c.opened();
        assert!(c.opening.is_none());
        assert!(c.heard("a", Some(&ask(false, "left"))).is_empty() && c.request.is_none(), "déjà répondue");
    }

    #[test]
    fn un_accord_garde_ne_sert_que_si_la_station_le_garde_aussi() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        assert_eq!(c.answer(Reply::Always)[0], Do::Keep);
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
        assert_eq!(called(&c.offer("a", true)[0]).0, &json!({ "call": "ask", "what": "screen", "place": "right" }));
        assert!(c.drop_opening().is_empty());
        let out = c.answered("a", Then::Offered { right: true }, &json!({ "code": 0, "value": { "id": "q", "what": "screen", "state": "accepted", "ticket": "t" } }));
        assert_eq!(called(&out[0]).0, &json!({ "call": "stop", "ask": "q" }));
        // Trop tard pour la demande : l'écran tout juste fait se retire.
        c.offer("a", true);
        c.drop_opening();
        let out = c.answered("a", Then::Opened { right: true }, &json!({ "code": 0, "value": { "near": "n" } }));
        assert_eq!(called(&out[0]).0, &json!({ "call": "stop", "ask": "n" }));
    }

    #[test]
    fn quelqu_un_d_autre_en_session_repond_d_abord() {
        let mut c = center();
        c.offer("a", false);
        assert!(c.answered("a", Then::Offered { right: false }, &json!({ "code": 0, "value": { "id": "q", "what": "screen", "state": "waiting" } })).is_empty());
        assert!(c.opening.is_some() && c.granted().is_empty());
        let news = |state: &str, more: Value| { let mut a = json!({ "id": "q", "what": "screen", "place": "left", "state": state }); a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone()); json!({ "asked": [a] }) };
        c.heard("a", Some(&news("accepted", json!({ "ticket": "t" }))));
        assert_eq!(called(&c.granted()[0]).1, &Then::Opened { right: false });
        assert!(c.granted().is_empty(), "une seule fois");
        // Refusée, elle le dit.
        let mut c = center();
        c.offer("a", false);
        c.heard("a", Some(&news("ended", json!({ "end": "refused", "to_name": "iPad" }))));
        assert!(matches!(&c.granted()[0], Do::Problem(t) if t.contains("iPad")) && c.opening.is_none());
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
        let out = c.answered("a", Then::Offered { right: true }, &json!({ "code": 1, "kind": "locked", "error": "…" }));
        assert!(matches!(&out[0], Do::Problem(t) if t.contains("Atelier")) && c.opening.is_none());
    }

    #[test]
    fn un_accord_se_retire_des_deux_cotes() {
        let mut c = center();
        c.heard("a", Some(&ask(false, "right")));
        c.answer(Reply::Always);
        c.answered("a", Then::Agreements, &json!({ "code": 0, "value": [{ "id": "g", "use": "display", "given": true, "other": { "id": "k", "name": "iPad" } }, { "id": "h", "use": "display", "given": false }] }));
        assert_eq!(c.accepted().iter().map(|a| a.1.as_str()).collect::<Vec<_>>(), ["iPad"]);
        let out = c.revoke("g");
        assert!(out[0] == Do::Keep && called(&out[1]).0["call"] == "drop" && c.given()["given"].as_array().unwrap().is_empty() && c.accepted().is_empty());
    }
}
