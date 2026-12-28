//! Réveiller un ordinateur par un autre, allumé sur le même réseau
//! (docs/reveil.md). Tout se passe ici, pour toutes les apps :
//!
//! - **ce que l'app a vu** ([`Book`]) : chaque `GET /api/stream/info` réussi
//!   dit qu'un ordinateur est allumé, et par quel chemin le joindre. Hors de
//!   chez soi, l'app ne fait que demander au relais qui est là : elle donne
//!   alors ces ordinateurs à [`run`], qui les interroge au moment du réveil ;
//! - **présenter ses ordinateurs** : un appareil de confiance de deux
//!   ordinateurs du même réseau les présente l'un à l'autre, une fois. Il n'en
//!   donne que l'identité ; ils se disent le reste directement ;
//! - **la demande** ([`run`]) : à tous les ordinateurs allumés à la fois, avec
//!   le laissez-passer que l'ordinateur endormi a donné à cet appareil. Le
//!   paquet part toujours aussi de cet appareil : le double ne gêne pas.
//!
//! - **« Réveillé par… » changé pendant la veille** ([`choose`]) : le choix sert
//!   tout de suite, reste avec les cartes que l'app garde, et part à
//!   l'ordinateur dès qu'il est revu en ligne.
//!
//! « Envoyée » ne veut pas dire « réveillé » : l'app attend de revoir
//! l'ordinateur en ligne, et dit [`Outcome::silent`] s'il ne revient pas.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use kybernow_tunnel::wake as pass;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Choice, Pass, WakeError, WakeTarget};
use crate::computer::{SettingsAccess, SettingsError};
use crate::console::{Again, Answer, Console, Info};
use crate::i18n::{Lang, tr};

/// Un ordinateur vu il y a plus que ça n'est plus tenu pour allumé.
const FRESH: Duration = Duration::from_secs(3 * 60);
/// Deux ordinateurs déjà présentés sans succès : pas à chaque relevé.
const INTRODUCE_AGAIN: Duration = Duration::from_secs(10 * 60);
/// « Réveillé par… » pas enregistré (prêt commencé, réseau) : nouvel essai.
const CHOICE_AGAIN: Duration = Duration::from_secs(30);
const ASK_WITHIN: Duration = Duration::from_secs(8);
/// Ordinateurs interrogés à la fois : plus qu'une Station n'en connaît.
const MAX_FOUND: usize = 16;

/// `wake_pass` de `GET /api/stream/info`, tel que la Station le donne.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Offer {
    #[serde(flatten)]
    pass: Pass,
    /// Les ordinateurs qu'elle connaît déjà ; seulement pour un appareil de confiance.
    #[serde(default)]
    computers: Option<BTreeSet<String>>,
    /// Les réseaux où elle est (empreintes du routeur, comme elles se
    /// reconnaissent entre elles) ; de même.
    #[serde(default)]
    networks: BTreeSet<String>,
}

/// Ce que dit `wake_pass`.
#[derive(Debug, Clone, Default)]
pub(crate) enum WakePass {
    /// Absent : la Station est d'avant.
    #[default]
    TooOld,
    /// `null` : elle sait, mais pas pour cet appareil, ou pas en ce moment.
    /// Illisible (Station plus récente) : pareil, jamais une erreur de tout `info`.
    None,
    Some(Offer),
}

impl WakePass {
    fn take(&mut self) -> Option<Offer> {
        match std::mem::replace(self, Self::None) {
            Self::Some(offer) => Some(offer),
            other => {
                *self = other;
                None
            }
        }
    }
}

pub(crate) fn lenient<'de, D: serde::Deserializer<'de>>(d: D) -> Result<WakePass, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).map_or(WakePass::None, WakePass::Some))
}

/// Un ordinateur qui vient de répondre.
#[derive(Clone)]
struct Seen {
    id: String,
    name: String,
    again: Again,
    at: Instant,
    /// Sa Station est d'avant le réveil entre ordinateurs.
    too_old: bool,
    /// Elle prend les demandes de cet appareil.
    knows: bool,
    /// Ceux qu'elle connaît, si cet appareil peut les lui présenter maintenant.
    computers: Option<BTreeSet<String>>,
    /// Ses réseaux, pour ne pas présenter la maison au bureau : deux foyers
    /// ont souvent la même plage d'adresses, jamais le même routeur.
    networks: BTreeSet<String>,
}

impl Seen {
    /// `None` : pas de certificat vu, ou pas un ordinateur à soi (invitation).
    fn new(again: Again, info: &Info, offer: Option<&Offer>) -> Option<Seen> {
        let id = pass::station_id(again.fingerprint()?)?;
        if info.access.as_ref().is_some_and(|a| a.role == crate::computer::Role::Invited) {
            return None;
        }
        let open = info.settings_access() == SettingsAccess::Open;
        Some(Seen {
            id,
            name: info.hostname.clone(),
            again,
            at: Instant::now(),
            too_old: matches!(info.wake_pass, WakePass::TooOld),
            knows: offer.is_some(),
            computers: offer.and_then(|o| o.computers.clone()).filter(|_| open),
            networks: offer.map(|o| o.networks.clone()).unwrap_or_default(),
        })
    }
}

/// À `to`, présenter l'ordinateur `id`.
#[derive(Clone)]
struct Introduction {
    to: Again,
    id: String,
    name: String,
}

#[derive(Default)]
pub(crate) struct Book {
    seen: Vec<Seen>,
    introduced: HashMap<(String, String), Instant>,
    /// « Réveillé par… », choisi pendant que l'ordinateur dort ; et quand on a
    /// essayé de le lui dire.
    pending: HashMap<String, (Choice, Option<Instant>)>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn with_book<T>(f: impl FnOnce(&mut Book) -> T) -> T {
    f(BOOK.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// Un `info` réussi : range le billet avec la première carte, que l'app garde,
/// et note que cet ordinateur est allumé.
pub(crate) fn seen(console: &Console, info: &mut Info) {
    let again = console.again();
    // Un ordinateur ne donne un billet que pour lui-même.
    let id = again.fingerprint().and_then(pass::station_id);
    let mut offer = info.wake_pass.take().filter(|o| id.as_ref() == Some(&o.pass.id));
    if let Some(o) = &mut offer {
        let (pending, tell) = with_book(|b| b.returned(&o.pass, info.settings_access()));
        o.pass.pending = pending.clone();
        if let Some(choice) = pending.filter(|_| tell) {
            tell_choice(again.clone(), o.pass.id.clone(), choice);
        }
    }
    if let (Some(first), Some(o)) = (info.wake.first_mut(), &offer) {
        first.pass = Some(o.pass.clone());
    }
    let Some(seen) = Seen::new(again, info, offer.as_ref()) else { return };
    let introductions = with_book(|b| b.note(seen));
    if introductions.is_empty() {
        return;
    }
    let spawned = std::thread::Builder::new().name("presenter".into()).spawn(move || {
        for i in introductions {
            match i.to.console().introduce_computer(&i.id, &i.name) {
                Ok(_) => log::info!("réveil : « {} » présenté à un autre ordinateur", i.name),
                Err(e) => log::info!("réveil : « {} » pas présenté : {}", i.name, e.kind()),
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("réveil : ordinateurs pas présentés ({e})");
    }
}

/// Dit à l'ordinateur revenu le choix fait pendant qu'il dormait.
fn tell_choice(to: Again, id: String, choice: Choice) {
    let spawned = std::thread::Builder::new().name("reveille-par".into()).spawn(move || {
        let done = match to.console().set_woken_by_since(choice.by.as_deref(), choice.changes) {
            Ok(_) => true,
            // Plus de confiance, un ordinateur qu'il ne connaît plus, ou un choix
            // plus récent fait ailleurs : celui-ci ne vaut plus.
            Err(e) => {
                log::info!("réveil : « Réveillé par » pas enregistré : {}", e.kind());
                e.is_access() || matches!(e, SettingsError::Invalid { .. })
            }
        };
        with_book(|b| {
            if done && b.pending.get(&id).is_some_and(|(c, _)| *c == choice) {
                b.pending.remove(&id);
            }
        });
    });
    if let Err(e) = spawned {
        log::warn!("réveil : choix pas envoyé ({e})");
    }
}

/// « Réveillé par… » pendant que l'ordinateur dort. `targets` : ses cartes, que
/// l'app garde ensuite telles quelles. Faux sans billet : rien à choisir.
/// Ordinateur allumé : [`Console::set_woken_by`].
pub fn choose(targets: &mut [WakeTarget], by: Option<&str>) -> bool {
    let Some(p) = targets.iter_mut().find_map(|t| t.pass.as_mut()) else { return false };
    p.pending = (p.by.as_deref() != by).then(|| Choice { by: by.map(Into::into), changes: p.changes });
    with_book(|b| match &p.pending {
        Some(c) => b.pending.insert(p.id.clone(), (c.clone(), None)),
        None => b.pending.remove(&p.id),
    });
    true
}

/// Au lancement de l'app, pour chaque ordinateur : un choix fait avant attend
/// peut-être son retour.
pub fn remember(targets: &[WakeTarget]) {
    if let Some(p) = targets.iter().find_map(|t| t.pass.as_ref())
        && let Some(c) = &p.pending
    {
        with_book(|b| b.pending.insert(p.id.clone(), (c.clone(), None)));
    }
}

/// « Réveillé par… », à montrer quand l'ordinateur `name` dort : `by` (une
/// Station, ou nul, Auto), `pending`, et alors `text`, « enregistré à son
/// réveil ». `null` sans billet.
pub fn choice_json(targets: &[WakeTarget], lang: Lang, name: &str) -> Value {
    let Some(p) = targets.iter().find_map(|t| t.pass.as_ref()) else { return Value::Null };
    json!({
        "by": p.pending.as_ref().map_or(&p.by, |c| &c.by),
        "pending": p.pending.is_some(),
        "text": p.pending.as_ref().map(|_| tr(lang, "wake.pending", &[("name", name)])),
    })
}

impl Book {
    /// L'ordinateur est revenu : le choix qui l'attend encore, et s'il faut le
    /// lui dire maintenant.
    fn returned(&mut self, p: &Pass, access: SettingsAccess) -> (Option<Choice>, bool) {
        let Some((choice, tried)) = self.pending.get_mut(&p.id) else { return (None, false) };
        // Déjà le sien, changé ailleurs depuis, ou cet appareil ne règle plus cet ordinateur.
        if choice.by == p.by || choice.changes != p.changes || !matches!(access, SettingsAccess::Open | SettingsAccess::Lent) {
            self.pending.remove(&p.id);
            return (None, false);
        }
        let tell = access == SettingsAccess::Open && tried.is_none_or(|t| t.elapsed() >= CHOICE_AGAIN);
        if tell {
            *tried = Some(Instant::now());
        }
        (Some(choice.clone()), tell)
    }

    /// Note un ordinateur allumé ; rend les présentations à faire.
    fn note(&mut self, new: Seen) -> Vec<Introduction> {
        self.seen.retain(|s| s.at.elapsed() < FRESH && s.id != new.id);
        self.introduced.retain(|_, at| at.elapsed() < INTRODUCE_AGAIN);
        let mut out = Vec::new();
        for other in &self.seen {
            if new.networks.is_disjoint(&other.networks) {
                continue;
            }
            // Dans les deux sens, et seulement si cet appareil est de confiance des deux.
            let (Some(a), Some(b)) = (&new.computers, &other.computers) else { continue };
            for (to, known, about) in [(&new, a, other), (other, b, &new)] {
                let pair = (to.id.clone(), about.id.clone());
                if known.contains(&about.id) || self.introduced.contains_key(&pair) {
                    continue;
                }
                self.introduced.insert(pair, Instant::now());
                out.push(Introduction { to: to.again.clone(), id: about.id.clone(), name: about.name.clone() });
            }
        }
        self.seen.push(new);
        out
    }

    /// Les autres ordinateurs allumés, le plus récemment vu d'abord.
    fn helpers(&self, asleep: Option<&str>) -> Vec<Seen> {
        let mut list: Vec<Seen> = self.seen.iter().filter(|s| s.at.elapsed() < FRESH && Some(s.id.as_str()) != asleep).cloned().collect();
        list.sort_by_key(|s| std::cmp::Reverse(s.at));
        list
    }
}

/// Pourquoi aucun autre ordinateur n'a pu envoyer la demande.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// Aucun autre ordinateur allumé en ce moment.
    NoneOn,
    /// L'ordinateur à réveiller n'a pas donné de billet : sa Station est
    /// d'avant, ou il n'a pas été vu depuis.
    NoPass,
    /// Aucun de ceux qui sont allumés ne le connaît, ou n'est sur son réseau.
    Unknown,
    /// Celui de « Réveillé par… » n'est pas allumé.
    ChosenOff,
    /// La Station de cet ordinateur allumé est trop ancienne.
    TooOld(String),
    /// Elle est à jour, mais ne prend pas les demandes de cet appareil (venu
    /// par une invitation, ou ses droits ne se lisent pas en ce moment).
    NotOffered(String),
    /// Elle a refusé, et le dit.
    Refused { code: String, message: String },
}

impl Why {
    pub fn kind(&self) -> &str {
        match self {
            Self::NoneOn => "none_on",
            Self::NoPass => "no_pass",
            Self::Unknown => "unknown",
            Self::ChosenOff => "chosen_off",
            Self::TooOld(_) => "too_old",
            Self::NotOffered(_) => "not_offered",
            Self::Refused { code, .. } => code,
        }
    }

    pub fn text(&self, lang: Lang) -> String {
        match self {
            Self::TooOld(name) | Self::NotOffered(name) => tr(lang, &format!("wake.{}", self.kind()), &[("par", name)]),
            Self::Refused { message, .. } => message.clone(),
            other => tr(lang, &format!("wake.{}", other.kind()), &[]),
        }
    }

    /// Le plus utile à dire : ce que la personne peut changer.
    fn weight(&self) -> u8 {
        match self {
            Self::NoneOn => 0,
            Self::Unknown => 1,
            Self::NoPass | Self::ChosenOff | Self::NotOffered(_) => 2,
            Self::TooOld(_) => 3,
            Self::Refused { .. } => 4,
        }
    }
}

/// Ce qu'a donné une demande de réveil.
#[derive(Debug)]
pub struct Outcome {
    /// L'ordinateur qui a envoyé la demande ; `None` : cet appareil.
    pub by: Option<String>,
    /// Pourquoi ce n'est pas un autre ordinateur.
    pub why: Option<Why>,
    /// Rien n'est parti, d'aucun côté.
    pub error: Option<WakeError>,
}

impl Outcome {
    pub fn sent(&self) -> bool {
        self.error.is_none()
    }

    /// Pendant l'attente : qui a envoyé la demande. Jamais « réveillé ».
    pub fn text(&self, lang: Lang) -> String {
        match (&self.error, &self.by) {
            (Some(e), _) => self.why.as_ref().filter(|w| w.weight() > 1).map_or_else(|| e.text(lang), |w| w.text(lang)),
            (None, Some(par)) => format!("{} {}", tr(lang, "wake.sent_by", &[("par", par)]), tr(lang, "wake.wait", &[])),
            (None, None) => format!("{} {}", tr(lang, "wake.sent_here", &[]), tr(lang, "wake.wait", &[])),
        }
    }

    /// L'ordinateur n'est pas revenu : ce qu'on sait, et quoi vérifier.
    pub fn silent(&self, lang: Lang, name: &str) -> String {
        let check = tr(lang, "wake.check", &[]);
        match (&self.by, &self.why) {
            (Some(par), _) => format!("{} {check}", tr(lang, "wake.silent_by", &[("par", par), ("name", name)])),
            (None, Some(why)) => format!("{} {}", why.text(lang), check),
            (None, None) => check,
        }
    }

    /// Pour les ponts des apps : `sent`, `by`, `why`, `no_target`, `text`, `silent`.
    pub fn to_json(&self, lang: Lang, name: &str) -> Value {
        json!({
            "sent": self.sent(),
            "by": self.by,
            "why": self.why.as_ref().map(Why::kind),
            "no_target": matches!(self.error, Some(WakeError::NoTarget)),
            "text": self.text(lang),
            "silent": self.silent(lang, name),
        })
    }
}

/// Réveille un ordinateur : depuis cet appareil, et par les autres allumés sur
/// son réseau. `targets` : ses cartes, telles que l'app les garde. `away` : les
/// autres ordinateurs que le relais dit présents (« Hors de chez vous »),
/// chacun par sa route du relais. Rend la main dès qu'un ordinateur dit
/// « envoyé » ; au pire en 8 s chez soi, 16 s hors de chez soi (et 8 s de plus
/// quand un choix de « Réveillé par… » attend son retour) : hors du fil de
/// l'interface.
pub fn run(targets: &[WakeTarget], away: &[&Console]) -> Outcome {
    run_with(targets, away, super::send)
}

fn run_with(targets: &[WakeTarget], away: &[&Console], send: impl FnOnce(&[WakeTarget]) -> Result<usize, WakeError>) -> Outcome {
    // D'abord le plus court : chez soi, le paquet est déjà parti pendant qu'on demande.
    let here = send(targets);
    find(away);
    let known = targets.iter().find_map(|t| t.pass.as_ref());
    let helpers = with_book(|b| b.helpers(known.map(|p| p.id.as_str())));
    outcome(targets, helpers, here)
}

/// « Essayer le réveil » : la demande par cet ordinateur-là seulement, et rien
/// depuis cet appareil. `by` : sa console, par le chemin qui le joint en ce
/// moment. « Réveillé par… » n'y change rien : c'est la personne qui choisit, et
/// l'ordinateur endormi a déjà dit à qui il fait confiance. 16 s au plus, hors
/// du fil de l'interface.
pub fn from(targets: &[WakeTarget], by: &Console) -> Outcome {
    if let Err(e) = by.info_within(ASK_WITHIN) {
        log::info!("réveil : {} pas joint : {e}", by.host());
    }
    let id = by.again().fingerprint().and_then(pass::station_id);
    let helper = with_book(|b| b.helpers(None)).into_iter().find(|h| Some(&h.id) == id.as_ref());
    let asked = match (helper, targets.iter().find_map(|t| t.pass.as_ref())) {
        (None, _) => Err(Why::NoneOn),
        (_, None) => Err(Why::NoPass),
        (Some(h), _) if h.too_old => Err(Why::TooOld(h.name)),
        (Some(h), _) if !h.knows => Err(Why::NotOffered(h.name)),
        (Some(h), Some(p)) => ask(&h, p).map(|()| h.name),
    };
    match asked {
        Ok(name) => Outcome { by: Some(name), why: None, error: None },
        Err(why) => Outcome { by: None, why: Some(why), error: Some(WakeError::NotByIt) },
    }
}

/// Fait `work` pour chacun, tous à la fois, et passe les réponses à `take`
/// dans l'ordre où elles viennent, jusqu'à ce qu'il dise vrai ou que
/// [`ASK_WITHIN`] soit passé. Les retardataires finissent seuls.
fn all_at_once<T: Send + 'static, R: Send + 'static>(items: Vec<T>, work: fn(T) -> R, mut take: impl FnMut(R) -> bool) {
    let until = Instant::now() + ASK_WITHIN;
    let (tx, rx) = std::sync::mpsc::channel();
    for item in items.into_iter().take(MAX_FOUND) {
        let tx = tx.clone();
        let spawned = std::thread::Builder::new().name("reveil".into()).spawn(move || {
            let _ = tx.send(work(item));
        });
        if let Err(e) = spawned {
            log::warn!("réveil : ordinateur pas interrogé ({e})");
        }
    }
    drop(tx);
    while let Ok(r) = rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if take(r) {
            return;
        }
    }
}

/// Interroge les ordinateurs joints par le relais ; ceux qui répondent sont
/// notés ([`seen`]). Un ordinateur vu chez soi l'est de nouveau : son adresse
/// d'alors ne mène plus à rien depuis la 4G.
fn find(away: &[&Console]) {
    let known = with_book(|b| b.helpers(None));
    let new = |c: &&&Console| !c.relay().and_then(|r| pass::station_id(&r.admin_fp)).is_some_and(|id| known.iter().any(|h| h.id == id && h.again.by_relay()));
    let ask = |again: Again| {
        let c = again.console();
        if let Err(e) = c.info_within(ASK_WITHIN) {
            log::info!("réveil : {} pas joint : {e}", c.host());
        }
    };
    all_at_once(away.iter().filter(new).map(|c| c.again()).collect(), ask, |()| false);
}

fn outcome(targets: &[WakeTarget], helpers: Vec<Seen>, here: Result<usize, WakeError>) -> Outcome {
    match by_another(targets, helpers) {
        Ok(by) => Outcome { by: Some(by), why: None, error: None },
        Err(why) => {
            log::info!("réveil : pas par un autre ordinateur ({})", why.kind());
            Outcome { by: None, why: Some(why), error: here.err() }
        }
    }
}

/// Le nom de l'ordinateur qui a envoyé la demande.
fn by_another(targets: &[WakeTarget], mut helpers: Vec<Seen>) -> Result<String, Why> {
    if helpers.is_empty() {
        return Err(Why::NoneOn);
    }
    let Some(p) = targets.iter().find_map(|t| t.pass.as_ref()) else { return Err(Why::NoPass) };
    // Un choix fait pendant la veille passe d'abord. L'ordinateur n'en sait rien :
    // celui qu'il avait choisi est peut-être le seul à le connaître encore.
    let turns: Vec<Vec<Seen>> = match (p.pending.as_ref().map_or(&p.by, |c| &c.by), &p.by) {
        (None, _) => vec![helpers],
        (Some(chosen), before) => [Some(chosen), before.as_ref().filter(|b| *b != chosen)]
            .into_iter()
            .flatten()
            .map(|id| helpers.extract_if(.., |h| h.id == *id).collect())
            .collect(),
    };
    if turns.iter().all(Vec::is_empty) {
        return Err(Why::ChosenOff);
    }
    let mut worst = Why::Unknown;
    for turn in turns {
        let mut asked = Vec::new();
        for h in turn {
            let why = match (h.too_old, h.knows) {
                (true, _) => Why::TooOld(h.name),
                (_, false) => Why::NotOffered(h.name),
                _ => {
                    asked.push((h, p.clone()));
                    continue;
                }
            };
            if why.weight() > worst.weight() {
                worst = why;
            }
        }
        let mut by = None;
        all_at_once(asked, |(h, p)| ask(&h, &p).map(|()| h.name), |r| {
            match r {
                Ok(name) => by = Some(name),
                Err(why) if why.weight() > worst.weight() => worst = why,
                Err(_) => {}
            }
            by.is_some()
        });
        if let Some(by) = by {
            return Ok(by);
        }
    }
    Err(worst)
}

/// `POST /api/wake` : le laissez-passer est celui de la Station dont on vient
/// de vérifier le certificat, jamais celui d'un nom qu'elle se donne.
fn ask(h: &Seen, p: &Pass) -> Result<(), Why> {
    let console = h.again.console();
    let body = json!({ "id": p.id, "pass": pass::pass(&p.ticket, &h.id) });
    let reply = console.retry_on_refused_token(|| {
        let sent = console.request("POST", "api/wake", ASK_WITHIN).send_json(&body);
        match sent {
            Err(ureq::Error::Status(401, _)) => Err(console.failure(sent.unwrap_err())),
            sent => console.answer(sent),
        }
    });
    match reply {
        Ok(Answer::Ok(r)) => match r.into_json::<Value>() {
            Ok(v) if v["sent"] == true => Ok(()),
            // Une Station d'avant rend parfois sa page (200, HTML).
            _ => Err(Why::TooOld(h.name.clone())),
        },
        Ok(Answer::Refused(r)) => {
            let code = r.body.get("code").and_then(Value::as_str).unwrap_or_default().to_string();
            let message = r.body.get("error").and_then(Value::as_str).unwrap_or_default().to_string();
            Err(match (r.status, code.as_str()) {
                (404, "") | (405, _) | (403, "relay_forbidden") => Why::TooOld(h.name.clone()),
                (_, "unknown_computer" | "other_network") => Why::Unknown,
                _ if message.is_empty() => Why::Unknown,
                _ => Why::Refused { code, message },
            })
        }
        // Éteint ou parti entre-temps.
        Err(e) => {
            log::info!("réveil : « {} » pas joint : {e}", h.name);
            Err(Why::Unknown)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::tests::{fake_admin_pinned, fake_admin_saying};

    const TICKET: &str = "abcdefghijklmnopqrstuvwxyz234567";

    fn info(v: Value) -> Info {
        serde_json::from_value(v).unwrap()
    }

    fn trusted(known: &[String]) -> Value {
        json!({ "hostname": "Mac", "access": { "role": "trusted", "settings": true }, "wake": [{ "mac": "02:4B:4E:00:00:01", "broadcast": "10.0.0.255" }], "wake_pass": { "id": "", "ticket": TICKET, "computers": known, "networks": ["maison"] } })
    }

    fn console(port: u16, fp: &str) -> Console {
        Console::new("127.0.0.1", port, "ipad", "secret", Some(fp.to_string()))
    }

    /// Un ordinateur allumé, sans l'avoir vraiment appelé.
    fn on(port: u16, fp: &str, name: &str, i: Value) -> Seen {
        let mut i = info(i);
        let offer = i.wake_pass.take();
        let mut again = console(port, fp).again();
        again.set_fingerprint(fp);
        Seen { name: name.into(), ..Seen::new(again, &i, offer.as_ref()).unwrap() }
    }

    fn fp(n: u8) -> String {
        format!("sha256:{}", vec![format!("{n:02x}"); 32].join(":"))
    }

    fn target(by: Option<String>) -> Vec<WakeTarget> {
        vec![WakeTarget { mac: "02:4B:4E:00:00:09".into(), pass: Some(Pass { id: "09".repeat(32), ticket: TICKET.into(), by, changes: 0, pending: None }), ..Default::default() }]
    }

    /// L'ordinateur allumé envoie ; le réseau de cet appareil ne sert pas.
    #[test]
    fn par_un_autre_ordinateur() {
        let (port, seen, fp) = fake_admin_pinned(vec![(200, "", r#"{"sent":true,"by":"x"}"#)]);
        let o = outcome(&target(None), vec![on(port, &fp, "Mac de l'atelier", trusted(&[]))], Ok(1));
        assert_eq!((o.by.as_deref(), o.sent()), (Some("Mac de l'atelier"), true));
        assert!(seen.lock().unwrap()[0].0.starts_with("POST /api/wake "));
        assert!(o.text(Lang::Fr).starts_with("Demande envoyée par Mac de l'atelier."), "{}", o.text(Lang::Fr));
        // Envoyé n'est pas réveillé.
        for lang in [Lang::Fr, Lang::En] {
            assert!(o.silent(lang, "PC").contains("Mac de l'atelier") && !o.silent(lang, "PC").contains("wake."));
        }
    }

    /// Hors de chez soi, l'app n'a que la liste du relais : les ordinateurs
    /// sont interrogés au moment du réveil, puis l'un d'eux envoie.
    #[test]
    fn hors_de_chez_soi() {
        let (port, seen, f) = fake_admin_saying(|fp| {
            let id = pass::station_id(fp).unwrap();
            let info = json!({ "hostname": "Mac de l'atelier", "access": { "role": "added" }, "wake": [], "wake_pass": { "id": id, "ticket": "t" } });
            vec![(200, "", Box::leak(info.to_string().into_boxed_str())), (200, "", r#"{"sent":true}"#)]
        });
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (on, off) = (console(port, &f), console(closed, &fp(5)));
        // Un autre identifiant que ceux des autres essais, qui partagent la liste.
        let mut t = target(Some(pass::station_id(&f).unwrap()));
        t[0].pass.as_mut().unwrap().id = "ee".repeat(32);
        // Et cet appareil envoie toujours aussi, avant de demander.
        let mut here = 0;
        let o = run_with(&t, &[&off, &on], |cards| {
            assert!(cards == t && seen.lock().unwrap().is_empty());
            here += 1;
            Err(WakeError::NoTarget)
        });
        assert_eq!((o.by.as_deref(), o.sent(), here), (Some("Mac de l'atelier"), true, 1));
        let lines: Vec<String> = seen.lock().unwrap().iter().map(|(l, _)| l.clone()).collect();
        assert!(lines[0].starts_with("GET /api/stream/info ") && lines[1].starts_with("POST /api/wake "), "{lines:?}");
    }

    /// Un ordinateur qui ne sait pas : le suivant ; aucun : cet appareil.
    #[test]
    fn l_un_apres_l_autre_puis_cet_appareil() {
        let (p1, _, f1) = fake_admin_pinned(vec![(404, "", r#"{"error":"inconnu","code":"unknown_computer"}"#); 2]);
        let (p2, _, f2) = fake_admin_pinned(vec![(200, "", r#"{"sent":true}"#)]);
        let first = || on(p1, &f1, "Un", trusted(&[]));
        assert_eq!(outcome(&target(None), vec![first(), on(p2, &f2, "Deux", trusted(&[]))], Ok(1)).by.as_deref(), Some("Deux"));
        let o = outcome(&target(None), vec![first()], Ok(4));
        assert_eq!((o.by.clone(), o.why.clone(), o.sent()), (None, Some(Why::Unknown), true));
        assert!(o.text(Lang::Fr).starts_with("Demande envoyée par cet appareil."));
    }

    /// Tous à la fois : ceux qui refusent n'empêchent pas le dernier d'envoyer,
    /// et celui qui ne répond pas ne le retarde pas.
    #[test]
    fn tous_a_la_fois() {
        let refuses = |i: usize| {
            let (p, _, f) = fake_admin_pinned(vec![(404, "", r#"{"error":"inconnu","code":"unknown_computer"}"#)]);
            on(p, &f, &format!("Non {i}"), trusted(&[]))
        };
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let (p, _, f) = fake_admin_pinned(vec![(200, "", r#"{"sent":true}"#)]);
        let mut helpers = vec![on(silent.local_addr().unwrap().port(), &fp(7), "Muet", trusted(&[]))];
        helpers.extend((0..6).map(refuses));
        helpers.push(on(p, &f, "Le bon", trusted(&[])));
        let start = Instant::now();
        assert_eq!(outcome(&target(None), helpers, Ok(1)).by.as_deref(), Some("Le bon"));
        assert!(start.elapsed() < ASK_WITHIN / 2);
    }

    /// « Essayer le réveil » : cet ordinateur-là, un seul, et la raison s'il ne peut pas.
    #[test]
    fn par_celui_ci_seulement() {
        let offer = |fp: &str| {
            let info = json!({ "hostname": "Mac de l'atelier", "access": { "role": "added" }, "wake_pass": { "id": pass::station_id(fp).unwrap(), "ticket": "t" } });
            (200, "", &*Box::leak(info.to_string().into_boxed_str()))
        };
        let (port, seen, f) = fake_admin_saying(|fp| vec![offer(fp), (200, "", r#"{"sent":true}"#), offer(fp), (404, "", r#"{"error":"inconnu","code":"unknown_computer"}"#)]);
        // « Réveillé par » un autre : c'est la personne qui choisit.
        let t = target(Some("77".repeat(32)));
        let o = from(&t, &console(port, &f));
        assert_eq!((o.by.as_deref(), o.sent()), (Some("Mac de l'atelier"), true));
        let o = from(&t, &console(port, &f));
        assert_eq!((o.by.clone(), o.sent(), o.why.clone()), (None, false, Some(Why::Unknown)));
        assert!(!o.text(Lang::Fr).starts_with("wake.") && !o.text(Lang::Fr).contains("cet appareil"), "{}", o.text(Lang::Fr));
        assert_eq!(seen.lock().unwrap().len(), 4);
        // Éteint, ou sans billet.
        assert_eq!(from(&t, &console(1, &fp(0x41))).why, Some(Why::NoneOn));
    }

    /// Vu en Wi-Fi il y a un instant, puis la 4G : il est interrogé de nouveau,
    /// par le relais. Déjà vu par le relais : pas deux fois.
    #[test]
    fn du_wifi_a_la_4g() {
        let relay = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = relay.local_addr().unwrap().to_string();
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = calls.clone();
        std::thread::spawn(move || relay.incoming().for_each(|_| _ = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let calls = || calls.load(std::sync::atomic::Ordering::SeqCst);
        let f = fp(0x77);
        let mut away = console(1, &f);
        away.set_relay(crate::relay::RelayRoute { server, station: "a".repeat(26), admin_fp: f.clone() });
        with_book(|b| b.note(on(1, &f, "Mac", trusted(&[]))));
        find(&[&away]);
        let asked = calls();
        assert!(asked > 0, "interrogé par le relais");
        with_book(|b| b.note(Seen { again: away.again(), ..on(1, &f, "Mac", trusted(&[])) }));
        find(&[&away]);
        assert_eq!(calls(), asked);
    }

    /// Versions d'avant, des deux côtés : un message clair, et l'envoi d'avant.
    #[test]
    fn stations_d_avant() {
        let old = json!({ "hostname": "Mac", "station": { "version": "0.13.5" } });
        let o = outcome(&target(None), vec![on(1, &fp(1), "Vieux Mac", old)], Ok(1));
        assert_eq!(o.why, Some(Why::TooOld("Vieux Mac".into())));
        assert!(o.silent(Lang::Fr, "PC").contains("Vieux Mac"));
        // La route manque : 404 sans code sur le réseau, 403 de la garde par le relais, ou la page d'Admin.
        for (status, body) in [(404, r#"{"error":"route inconnue"}"#), (403, r#"{"error":"non","code":"relay_forbidden"}"#), (405, ""), (200, "<html>")] {
            let (port, _, fp) = fake_admin_pinned(vec![(status, "", body)]);
            let o = outcome(&target(None), vec![on(port, &fp, "Mac", trusted(&[]))], Ok(1));
            assert_eq!(o.why, Some(Why::TooOld("Mac".into())), "{status}");
        }
        // L'ordinateur endormi est d'avant : pas de billet.
        let bare = vec![WakeTarget { mac: "02:4B:4E:00:00:09".into(), ..Default::default() }];
        assert_eq!(outcome(&bare, vec![on(1, &fp(1), "Mac", trusted(&[]))], Ok(1)).why, Some(Why::NoPass));
        assert_eq!(outcome(&bare, vec![], Ok(1)).why, Some(Why::NoneOn));
    }

    #[test]
    fn un_refus_se_dit() {
        let (port, _, f) = fake_admin_pinned(vec![(403, "", r#"{"error":"C'est coupé.","code":"off"}"#)]);
        let o = outcome(&target(None), vec![on(port, &f, "Mac", trusted(&[]))], Err(WakeError::NoTarget));
        assert_eq!((o.why.as_ref().unwrap().kind(), o.sent(), o.text(Lang::Fr).as_str()), ("off", false, "C'est coupé."));
        // À jour, mais pas pour cet appareil : ce n'est pas une Station trop ancienne.
        let view_only = json!({ "hostname": "Mac", "access": null, "wake_pass": null });
        let other = outcome(&target(None), vec![on(1, &fp(1), "Mac", view_only)], Ok(1));
        assert_eq!(other.why, Some(Why::NotOffered("Mac".into())));
        let v = o.to_json(Lang::En, "PC");
        assert_eq!((v["sent"].as_bool(), v["why"].as_str(), v["no_target"].as_bool()), (Some(false), Some("off"), Some(true)));
    }

    /// « Réveillé par… » : celui-là, et pas un autre.
    #[test]
    fn celui_qui_est_choisi() {
        let (port, _, f) = fake_admin_pinned(vec![(200, "", r#"{"sent":true}"#)]);
        let other = || on(1, &fp(1), "Un autre", trusted(&[]));
        let chosen = pass::station_id(&f).unwrap();
        assert_eq!(outcome(&target(Some(chosen.clone())), vec![other(), on(port, &f, "Choisi", trusted(&[]))], Ok(1)).by.as_deref(), Some("Choisi"));
        assert_eq!(outcome(&target(Some(chosen)), vec![other()], Ok(1)).why, Some(Why::ChosenOff));
        for why in [Why::NoneOn, Why::NoPass, Why::Unknown, Why::ChosenOff, Why::TooOld("Mac".into()), Why::NotOffered("Mac".into())] {
            for lang in [Lang::Fr, Lang::En] {
                assert!(!why.text(lang).starts_with("wake."), "{why:?}");
            }
        }
    }

    /// « Réveillé par… » changé pendant la veille : il sert tout de suite, puis
    /// celui que l'ordinateur avait choisi, seul à le connaître peut-être.
    #[test]
    fn choisi_pendant_la_veille() {
        let unknown = (404, "", r#"{"error":"inconnu","code":"unknown_computer"}"#);
        let ok = (200, "", r#"{"sent":true}"#);
        let (p1, _, f1) = fake_admin_pinned(vec![ok, unknown]);
        let (p2, _, f2) = fake_admin_pinned(vec![ok]);
        let (new, old) = (pass::station_id(&f1).unwrap(), pass::station_id(&f2).unwrap());
        let all = || vec![on(1, &fp(1), "Un autre", trusted(&[])), on(p2, &f2, "Ancien", trusted(&[])), on(p1, &f1, "Nouveau", trusted(&[]))];
        let mut t = target(Some(old.clone()));
        t[0].pass.as_mut().unwrap().id = "a1".repeat(32);
        assert_eq!(choice_json(&t, Lang::Fr, "PC"), json!({ "by": old, "pending": false, "text": null }));
        assert!(choose(&mut t, Some(&new)));
        let shown = choice_json(&t, Lang::Fr, "PC");
        assert_eq!((shown["by"].as_str(), shown["pending"].as_bool()), (Some(new.as_str()), Some(true)));
        assert!(shown["text"].as_str().unwrap().contains("PC"));
        // Gardé avec les cartes.
        let kept = crate::wake::targets_from_json(&serde_json::to_string(&t).unwrap());
        assert_eq!(kept, t);
        assert_eq!(outcome(&kept, all(), Ok(1)).by.as_deref(), Some("Nouveau"));
        assert_eq!(outcome(&kept, all(), Ok(1)).by.as_deref(), Some("Ancien"));
        // Revenir au choix de l'ordinateur : plus rien en attente.
        assert!(choose(&mut t, Some(&old)));
        assert_eq!(t[0].pass.as_ref().unwrap().pending, None);
        // Auto : tous, celui d'avant d'abord.
        choose(&mut t, None);
        let (p3, _, f3) = fake_admin_pinned(vec![ok]);
        t[0].pass.as_mut().unwrap().by = Some(pass::station_id(&f3).unwrap());
        assert_eq!(outcome(&t, vec![on(1, &fp(1), "Un autre", trusted(&[])), on(p3, &f3, "Ancien", trusted(&[]))], Ok(1)).by.as_deref(), Some("Ancien"));
        assert!(!choose(&mut [WakeTarget::default()], None));
    }

    /// À son retour, l'ordinateur l'apprend ; d'ici là, le choix ne se perd pas,
    /// même si l'app a été relancée entre-temps.
    #[test]
    fn enregistre_au_retour() {
        let (port, seen, f) = fake_admin_saying(|fp| {
            let id = pass::station_id(fp).unwrap();
            let info = |by: Value| -> &'static str {
                let v = json!({ "access": { "role": "trusted", "settings": true }, "wake": [{ "mac": "02:4B:4E:00:00:09" }], "wake_pass": { "id": id, "ticket": "t", "by": by } });
                Box::leak(v.to_string().into_boxed_str())
            };
            vec![(200, "", info(json!(null))), (200, "", r#"{"waking":null}"#), (200, "", info(json!("c3".repeat(32))))]
        });
        let mut t = target(None);
        t[0].pass.as_mut().unwrap().id = pass::station_id(&f).unwrap();
        choose(&mut t, Some(&"c3".repeat(32)));
        // L'app relancée ne connaît que ce qu'elle a gardé.
        with_book(|b| b.pending.remove(&pass::station_id(&f).unwrap()));
        remember(&t);
        let c = console(port, &f);
        let fresh = c.info().unwrap();
        assert_eq!(fresh.wake[0].pass.as_ref().unwrap().pending, t[0].pass.as_ref().unwrap().pending, "encore en attente");
        for _ in 0..100 {
            if seen.lock().unwrap().len() == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(seen.lock().unwrap()[1].0.starts_with("PUT /api/computer/wake/by "));
        assert!(seen.lock().unwrap()[1].0.contains(r#""changes":0"#), "{:?}", seen.lock().unwrap()[1]);
        let after = c.info().unwrap().wake.remove(0).pass.unwrap();
        assert_eq!((after.by, after.pending), (Some("c3".repeat(32)), None));
    }

    /// Un appareil qui n'est plus de confiance garde ce que dit l'ordinateur ;
    /// pendant un prêt, le choix attend.
    #[test]
    fn un_choix_qui_ne_vaut_plus() {
        let p = Pass { id: "b2".repeat(32), ticket: "t".into(), by: None, changes: 4, pending: None };
        let choice = Choice { by: Some("c3".repeat(32)), changes: 4 };
        let mut book = Book::default();
        book.pending.insert(p.id.clone(), (choice.clone(), None));
        assert_eq!(book.returned(&p, SettingsAccess::Lent), (Some(choice.clone()), false));
        assert_eq!(book.returned(&p, SettingsAccess::Open), (Some(choice.clone()), true));
        assert_eq!(book.returned(&p, SettingsAccess::Open), (Some(choice), false), "un essai à la fois");
        assert_eq!(book.returned(&p, SettingsAccess::NotTrusted), (None, false));
        assert!(book.pending.is_empty());
        // Changé ailleurs depuis : ni dit, ni gardé, même revenu à celui d'avant.
        // C'est aussi le cas d'un choix déjà enregistré, gardé par une app fermée trop tôt.
        book.pending.insert(p.id.clone(), (Choice { by: Some("c3".repeat(32)), changes: 3 }, None));
        assert_eq!(book.returned(&p, SettingsAccess::Open), (None, false));
        assert!(book.pending.is_empty());
    }

    /// Le laissez-passer va au certificat vérifié : une Station qui en montre
    /// un autre ne reçoit rien.
    #[test]
    fn rien_a_une_station_qui_a_change_de_certificat() {
        let (port, seen, _) = fake_admin_pinned(vec![(200, "", r#"{"sent":true}"#)]);
        let o = outcome(&target(None), vec![on(port, &fp(1), "Mac", trusted(&[]))], Ok(1));
        assert_eq!((o.by, o.why), (None, Some(Why::Unknown)));
        assert!(seen.lock().unwrap().is_empty());
    }

    /// Le billet se range avec la première carte, et suit le JSON de l'app.
    #[test]
    fn le_billet_est_garde_avec_les_cartes() {
        let body: &'static str = Box::leak(r#"{"hostname":"PC","wake":[{"mac":"02:4B:4E:00:00:09"},{"mac":"02:4B:4E:00:00:0A"}],"wake_pass":{"id":"ID","ticket":"t","by":null,"plus_tard":1}}"#.to_string().into_boxed_str());
        // Un ordinateur qui parle pour un autre : pas de billet.
        let (port, _, f) = fake_admin_pinned(vec![(200, "", body)]);
        assert!(console(port, &f).info().unwrap().wake[0].pass.is_none());
        let mut i = info(json!({ "wake": [{ "mac": "02:4B:4E:00:00:09" }], "wake_pass": { "id": "01".repeat(32), "ticket": TICKET } }));
        let mut c = console(1, &fp(1));
        c.see(&fp(1));
        super::seen(&c, &mut i);
        let kept = serde_json::to_string(&i.wake).unwrap();
        assert_eq!(crate::wake::targets_from_json(&kept)[0].pass.as_ref().unwrap().ticket, TICKET);
        assert!(!format!("{:?}", i.wake).contains(TICKET), "jamais dans un journal");
        assert!(serde_json::to_value(&i).unwrap().get("wake_pass").is_none());
        // `null`, ou une forme inconnue : le reste d'`info` se lit.
        for v in [json!(null), json!("x"), json!({ "id": 3 })] {
            assert!(info(json!({ "hostname": "PC", "wake_pass": v })).wake_pass.take().is_none());
        }
    }

    /// Présentés une fois, dans les deux sens, par un appareil de confiance des
    /// deux, et seulement s'ils semblent être du même réseau.
    #[test]
    fn presenter_ses_ordinateurs() {
        let ids = |list: Vec<Introduction>| list.into_iter().map(|i| i.name).collect::<BTreeSet<_>>();
        let (a, b) = (|known: &[String]| on(1, &fp(1), "A", trusted(known)), |known: &[String]| on(1, &fp(2), "B", trusted(known)));
        let mut book = Book::default();
        assert!(book.note(a(&[])).is_empty());
        assert_eq!(ids(book.note(b(&[]))), ["A".to_string(), "B".to_string()].into());
        assert!(book.note(a(&[])).is_empty(), "pas à chaque relevé");
        // Déjà connus de part et d'autre.
        let mut book = Book::default();
        book.note(a(&["02".repeat(32)]));
        assert_eq!(ids(book.note(b(&[]))), ["A".to_string()].into());
        // Ajouté sans confiance à l'un, ou un autre réseau : rien.
        for (field, value) in [("access", json!({ "role": "added" })), ("networks", json!(["bureau"])), ("networks", json!([]))] {
            let mut v = trusted(&[]);
            // Même plage d'adresses, autre routeur ; ou aucun de connu.
            match field {
                "networks" => v["wake_pass"][field] = value,
                _ => v[field] = value,
            }
            let mut book = Book::default();
            book.note(a(&[]));
            assert!(book.note(on(1, &fp(3), "C", v)).is_empty(), "{field}");
        }
        // Venu par une invitation : il n'est pas de la maison.
        let mut v = trusted(&[]);
        v["access"] = json!({ "role": "invited" });
        assert!(Seen::new(console(1, &fp(1)).again(), &info(v), None).is_none());
        assert_eq!(book.helpers(Some(&"01".repeat(32))).len(), 1);
    }
}
