//! Les jeux et les apps d'un ordinateur, sous lui à l'accueil
//! (docs/titres.md) : la liste que donne la Station, son ordre et ses textes,
//! ce que devient le titre choisi, et la copie gardée sur l'appareil ([`Store`])
//! pour la montrer aussi quand l'ordinateur dort.
//!
//! La Station décide de ce que cet appareil voit et peut lancer. L'app lui
//! envoie un identifiant ([`crate::session::SessionParams::title`]), rien
//! d'autre. Aucun nom de titre dans le journal.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::computer::SettingsError;
use crate::console::{Console, ConsoleError, Info};
use crate::i18n::{Catalog, Lang, tr};

/// Ce qu'on accepte d'une Station : elle en donne 1000 au plus.
const MAX_TITLES: usize = 2000;
const MAX_LIST: u64 = 4 * 1024 * 1024;
/// Une liste d'un prêt porte ses icônes.
const MAX_LENT: u64 = 8 * 1024 * 1024;
const MAX_IMAGE: u64 = 512 * 1024;
/// Images gardées par ordinateur.
const MAX_STORED: u64 = 40 * 1024 * 1024;

/// Les textes de l'accueil et des réglages (maquettes de la 0.90).
static LINK: Catalog = Catalog::new(include_str!("i18n/ecrans/link.fr.json"), include_str!("i18n/ecrans/link.en.json"));

/// D'où vient un titre. Une origine inconnue est une app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Steam,
    Epic,
    Gog,
    Ubisoft,
    #[default]
    App,
}

impl Source {
    pub const ALL: [Source; 5] = [Source::Steam, Source::Epic, Source::Gog, Source::Ubisoft, Source::App];

    pub fn key(self) -> &'static str {
        match self {
            Source::Steam => "steam",
            Source::Epic => "epic",
            Source::Gog => "gog",
            Source::Ubisoft => "ubisoft",
            Source::App => "app",
        }
    }

    pub fn parse(s: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|x| x.key() == s)
    }

    /// « Steam », « Epic Games », « Apps »…
    pub fn text(self, lang: Lang) -> String {
        LINK.tr(lang, &format!("titles.sources.{}", self.key()), &[])
    }
}

/// La dernière fois qu'il a été ouvert depuis Link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    /// Secondes Unix.
    pub at: u64,
    /// Durée de la partie ; absente d'une app.
    #[serde(default)]
    pub seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Title {
    pub id: String,
    pub name: String,
    /// Un jeu (une jaquette en portrait), sinon une app (une icône au centre).
    pub game: bool,
    pub source: Source,
    /// Son image ([`Console::title_image`]) ; sans elle, [`drawn`].
    pub image: Option<String>,
    /// L'image elle-même en base64 (les apps permises d'un prêt).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    pub favourite: bool,
    /// Montré à l'accueil (réglages ; toujours vrai ailleurs).
    pub shown: bool,
    pub opened: Option<Opened>,
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key)?.as_str().filter(|s| !s.is_empty())
}

fn yes(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Un nom d'image de la Station : jamais un chemin.
fn is_image(name: &str) -> bool {
    name.len() == 36 && [".jpg", ".png"].iter().any(|x| name.ends_with(x)) && name.as_bytes()[..32].iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
}

impl Title {
    fn read(v: &Value) -> Option<Title> {
        let id = text(v, "id").filter(|id| id.len() <= 160 && id.bytes().all(|b| b.is_ascii_graphic()))?;
        let name: String = text(v, "name")?.chars().filter(|c| !c.is_control()).take(120).collect();
        Some(Title {
            id: id.to_string(),
            name: Some(name).filter(|n| !n.trim().is_empty())?,
            game: text(v, "kind") == Some("game"),
            source: text(v, "source").and_then(Source::parse).unwrap_or_default(),
            image: text(v, "image").filter(|i| is_image(i)).map(str::to_string),
            data: text(v, "data").map(str::to_string),
            favourite: yes(v, "favourite"),
            shown: v.get("shown").and_then(Value::as_bool).unwrap_or(true),
            opened: v.get("opened").and_then(|o| serde_json::from_value(o.clone()).ok()),
        })
    }
}

/// `titles` de `info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitlesInfo {
    #[serde(default)]
    pub show: bool,
    /// Elle change quand la liste change.
    #[serde(default)]
    pub version: String,
}

/// `null`, ou une forme inattendue : rien à montrer.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<TitlesInfo>, D::Error> {
    Ok(serde_json::from_value(Value::deserialize(d)?).ok())
}

/// La liste d'un ordinateur, telle que cet appareil la voit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Titles {
    pub version: String,
    /// « Montrer les titres sur l'accueil ».
    pub show: bool,
    /// La Station lit encore ses bibliothèques, pour la première fois.
    pub reading: bool,
    /// Choisir un titre l'ouvre ; faux pour un invité, qui les voit seulement.
    pub can_launch: bool,
    /// Un favori changé ici vaut pour l'ordinateur ; sinon, pour cet appareil.
    pub can_change: bool,
    /// « Reprendre » : le dernier ouvert.
    pub resume: Option<String>,
    /// Dans l'ordre de l'accueil : celui à reprendre, les favoris, les récents,
    /// puis les autres.
    pub titles: Vec<Title>,
    /// Titres de l'ordinateur laissés de côté parce qu'il y en a trop.
    pub cut: u64,
}

impl Titles {
    /// Lit une réponse de la Station ; ce qui ne se lit pas est laissé de côté.
    pub fn read(v: &Value) -> Titles {
        let mut titles: Vec<Title> = Vec::new();
        for t in v.get("titles").and_then(Value::as_array).into_iter().flatten().filter_map(Title::read) {
            if titles.len() < MAX_TITLES && !titles.iter().any(|x| x.id == t.id) {
                titles.push(t);
            }
        }
        Titles {
            version: text(v, "version").unwrap_or_default().to_string(),
            show: yes(v, "show"),
            reading: yes(v, "reading"),
            cut: v.get("cut").and_then(Value::as_u64).unwrap_or(0),
            can_launch: yes(v, "can_launch"),
            can_change: yes(v, "can_change"),
            resume: text(v, "resume").filter(|r| titles.iter().any(|t| t.id == *r)).map(str::to_string),
            titles,
        }
    }

    /// Dans la forme de la Station, pour [`Store`].
    fn to_wire(&self) -> Value {
        let mut v = json!(self);
        for (w, t) in v["titles"].as_array_mut().into_iter().flatten().zip(&self.titles) {
            w["kind"] = json!(if t.game { "game" } else { "app" });
        }
        v
    }

    pub fn find(&self, id: &str) -> Option<&Title> {
        self.titles.iter().find(|t| t.id == id)
    }

    /// Les favoris derrière celui à reprendre, dans leur ordre.
    fn sort(&mut self) {
        let resume = self.resume.clone();
        self.titles.sort_by_key(|t| (Some(&t.id) != resume.as_ref(), !t.favourite));
    }

    /// Les origines présentes, pour le filtre de « Tout voir ». Moins de deux :
    /// pas de filtre.
    pub fn sources(&self) -> Vec<Source> {
        let found: Vec<Source> = Source::ALL.into_iter().filter(|s| self.titles.iter().any(|t| t.source == *s)).collect();
        if found.len() < 2 { Vec::new() } else { found }
    }

    /// « Tout voir » : la recherche ignore la casse et les accents, et trouve
    /// aussi par origine.
    pub fn search(&self, query: &str, source: Option<Source>, lang: Lang) -> Vec<&Title> {
        let q = plain(query.trim());
        self.titles
            .iter()
            .filter(|t| source.is_none_or(|s| t.source == s))
            .filter(|t| q.is_empty() || plain(&format!("{} {}", t.name, t.source.text(lang))).contains(&q))
            .collect()
    }

    /// Ce que dit « Tout voir » quand des titres sont laissés de côté.
    pub fn note(&self, lang: Lang) -> Option<String> {
        (self.cut > 0).then(|| tr(lang, if self.cut == 1 { "titles.note.cutOne" } else { "titles.note.cut" }, &[("n", &self.cut.to_string())]))
    }

    /// « Jeux et apps », ou « Apps » s'il n'y a aucun jeu.
    pub fn heading(&self, lang: Lang) -> String {
        let apps = !self.titles.is_empty() && self.titles.iter().all(|t| !t.game);
        LINK.tr(lang, if apps { "titles.apps" } else { "titles.mixte" }, &[])
    }
}

/// Sans casse ni accents des langues d'Europe.
fn plain(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(|c| {
            let s: &'static str = match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
                'ç' | 'ć' | 'č' => "c",
                'ď' | 'đ' => "d",
                'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' => "e",
                'ğ' => "g",
                'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' => "i",
                'ł' => "l",
                'ñ' | 'ń' | 'ň' => "n",
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => "o",
                'ř' => "r",
                'ś' | 'š' | 'ş' | 'ș' => "s",
                'ť' | 'ț' | 'ţ' => "t",
                'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => "u",
                'ý' | 'ÿ' => "y",
                'ź' | 'ż' | 'ž' => "z",
                'œ' => "oe",
                'æ' => "ae",
                'ß' => "ss",
                '’' => "'",
                _ => return vec![c],
            };
            s.chars().collect()
        })
        .collect()
}

/// La rangée sous l'ordinateur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shelf<'a> {
    /// Pas de rangée : le bloc prend la place. Station d'avant, titres coupés,
    /// aucun permis, ou rien à montrer à un invité.
    Hidden,
    /// « Lecture des jeux et des apps de {n}… »
    Reading,
    /// « Aucun jeu ni app pour l'instant ».
    Empty,
    Ready { resume: Option<&'a Title>, others: Vec<&'a Title> },
}

/// `max` : titres montrés après celui à reprendre.
pub fn shelf(titles: Option<&Titles>, max: usize) -> Shelf<'_> {
    let Some(t) = titles.filter(|t| t.show) else { return Shelf::Hidden };
    if t.titles.is_empty() {
        return match (t.reading, t.can_change) {
            (true, _) => Shelf::Reading,
            // Seul qui peut en choisir lit qu'il n'y en a pas.
            (false, true) => Shelf::Empty,
            (false, false) => Shelf::Hidden,
        };
    }
    let resume = t.resume.as_deref().and_then(|id| t.find(id));
    let others = t.titles.iter().filter(|x| Some(&x.id) != resume.map(|r| &r.id)).take(max).collect();
    Shelf::Ready { resume, others }
}

// --- Textes --------------------------------------------------------------------

const DAY: i64 = 86_400;

/// « Hier, 1 h 20 », « Dimanche, 45 min », « Il y a 3 semaines » ; jamais
/// ouvert : « Pas encore ouvert d'ici ». `now` : secondes Unix ;
/// `utc_offset` : décalage de l'heure locale, en secondes.
pub fn opened_text(opened: Option<Opened>, now: u64, utc_offset: i64, lang: Lang) -> String {
    let Some(o) = opened else { return LINK.tr(lang, "titles.jamais", &[]) };
    let local = |t: u64| t as i64 + utc_offset;
    let (at, now) = (local(o.at), local(now));
    let days = (now.div_euclid(DAY) - at.div_euclid(DAY)).max(0);
    let t = |k: &str, n: i64| tr(lang, &format!("titles.when.{k}"), &[("n", &n.to_string())]);
    let when = match days {
        0 => t(match at.rem_euclid(DAY) / 3600 { 0..12 => "morning", 12..18 => "afternoon", _ => "evening" }, 0),
        1 => t("yesterday", 0),
        // Le 1er janvier 1970 était un jeudi.
        2..7 => t(&format!("day{}", (at.div_euclid(DAY) + 4).rem_euclid(7)), 0),
        7..14 => t("lastWeek", 0),
        14..60 => t("weeks", days / 7),
        60..730 => t("months", days / 30),
        _ => t("years", days / 365),
    };
    match o.seconds.map(|s| length(s, lang)) {
        Some(length) => format!("{when}, {length}"),
        None => when,
    }
}

/// « 1 h 20 », « 45 min ».
fn length(seconds: u64, lang: Lang) -> String {
    let minutes = seconds / 60;
    let (h, m) = (minutes / 60, format!("{:02}", minutes % 60));
    let key = match (h, minutes % 60) {
        (0, 0) => "short",
        (0, _) => "minutes",
        (_, 0) => "hours",
        _ => "both",
    };
    let m = if key == "minutes" || lang == Lang::En { (minutes % 60).to_string() } else { m };
    tr(lang, &format!("titles.length.{key}"), &[("h", &h.to_string()), ("m", &m)])
}

/// Où en est le titre choisi (docs/titres.md, « Lancement »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Locked,
    Starting,
    Launcher,
    Updating,
    Open,
    Front,
    Late,
    Silent,
    Gone,
    Failed,
    Unknown,
}

impl State {
    pub const ALL: [State; 11] = [
        State::Locked,
        State::Starting,
        State::Launcher,
        State::Updating,
        State::Open,
        State::Front,
        State::Late,
        State::Silent,
        State::Gone,
        State::Failed,
        State::Unknown,
    ];

    pub fn key(self) -> &'static str {
        match self {
            State::Locked => "locked",
            State::Starting => "starting",
            State::Launcher => "launcher",
            State::Updating => "updating",
            State::Open => "open",
            State::Front => "front",
            State::Late => "late",
            State::Silent => "silent",
            State::Gone => "gone",
            State::Failed => "failed",
            State::Unknown => "unknown",
        }
    }

    /// Le titre ne s'ouvrira pas tout seul : à dire comme un problème.
    pub fn is_problem(self) -> bool {
        matches!(self, State::Late | State::Silent | State::Gone | State::Failed | State::Unknown)
    }

    /// Encore en route : le texte reste jusqu'au suivant.
    pub fn is_waiting(self) -> bool {
        matches!(self, State::Locked | State::Starting | State::Launcher | State::Updating)
    }
}

/// `title` de `prepare` et du signe de vie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub state: State,
    /// Le lanceur du jeu (« Steam »).
    pub launcher: Option<String>,
}

/// Un état qu'une version plus récente ajouterait n'est pas dit.
pub(crate) fn progress<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Progress>, D::Error> {
    let v = Value::deserialize(d)?;
    let state = text(&v, "state").and_then(|s| State::ALL.into_iter().find(|x| x.key() == s));
    Ok(state.map(|state| Progress { state, launcher: text(&v, "launcher").map(|l| l.chars().take(40).collect()) }))
}

impl Progress {
    /// Ce que l'app dit pendant la session. `title`, `computer` : leurs noms.
    /// Vide : rien à dire (il est ouvert, on le voit).
    pub fn text(&self, title: &str, computer: &str, lang: Lang) -> String {
        if self.state == State::Open {
            return String::new();
        }
        let key = match (self.state, &self.launcher) {
            (State::Launcher, None) => "starting".to_string(),
            (State::Updating | State::Silent, None) => format!("{}Alone", self.state.key()),
            _ => self.state.key().to_string(),
        };
        tr(lang, &format!("titles.state.{key}"), &[("title", title), ("computer", computer), ("launcher", self.launcher.as_deref().unwrap_or_default())])
    }
}

/// La jaquette dessinée d'un titre sans image : les mêmes initiales et la même
/// teinte dans toutes les apps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Drawn {
    /// Une ou deux lettres.
    pub initials: String,
    /// Une teinte parmi huit (0 à 7), toujours la même pour ce nom.
    pub tint: u8,
}

pub fn drawn(name: &str) -> Drawn {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let first = |w: &&str| w.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    // « Col de Minuit » : CM, sans les petits mots.
    let small = |w: &&&str| w.chars().count() > 2 || w.chars().all(|c| c.is_numeric() || c.is_uppercase());
    let strong: Vec<&&str> = words.iter().filter(small).collect();
    let initials = match strong.as_slice() {
        [] => words.first().map(first).unwrap_or_default(),
        [one] => first(one),
        [a, .., z] => format!("{}{}", first(a), first(z)),
    };
    let initials = if initials.is_empty() { name.trim().chars().take(1).collect() } else { initials };
    Drawn { initials, tint: Sha256::digest(plain(name).as_bytes())[0] % 8 }
}

// --- La Station ----------------------------------------------------------------

/// « Titres que voient les invités ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Guests {
    #[default]
    None,
    Favourites,
    Home,
}

impl Guests {
    pub fn key(self) -> &'static str {
        match self {
            Guests::None => "none",
            Guests::Favourites => "favourites",
            Guests::Home => "home",
        }
    }

    pub fn parse(s: &str) -> Guests {
        match s {
            "favourites" => Guests::Favourites,
            "home" => Guests::Home,
            _ => Guests::None,
        }
    }
}

/// Les réglages des titres : tous, cachés compris ([`Title::shown`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TitlesSettings {
    pub guests: Guests,
    pub list: Titles,
    /// Station Mac : bibliothèques sur un disque externe, pas lues tant que
    /// personne n'a demandé de relire la liste.
    pub left_out: u64,
}

impl TitlesSettings {
    fn read(v: &Value) -> TitlesSettings {
        TitlesSettings { left_out: v.get("left_out").and_then(Value::as_u64).unwrap_or(0), guests: Guests::parse(text(v, "guests").unwrap_or_default()), list: Titles { can_change: true, ..Titles::read(v) } }
    }

    /// Ce que la liste ne montre pas, et pourquoi ; vide : rien à dire.
    pub fn notes(&self, lang: Lang) -> Vec<String> {
        let outside = (self.left_out > 0).then(|| tr(lang, "titles.note.outside", &[]));
        self.list.note(lang).into_iter().chain(outside).collect()
    }

    /// Combien sont montrés à l'accueil.
    pub fn shown(&self) -> usize {
        self.list.titles.iter().filter(|t| t.shown).count()
    }
}

/// Une image, 512 Kio au plus.
fn image(resp: ureq::Response) -> Result<Vec<u8>, ConsoleError> {
    let mut bytes = Vec::new();
    resp.into_reader().take(MAX_IMAGE + 1).read_to_end(&mut bytes).map_err(|e| ConsoleError::Network(e.to_string()))?;
    let known = bytes.starts_with(&[0xff, 0xd8, 0xff]) || bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    if !known || bytes.len() as u64 > MAX_IMAGE {
        return Err(ConsoleError::Invalid("image".into()));
    }
    Ok(bytes)
}

fn list(resp: ureq::Response, max: u64) -> Result<Titles, ConsoleError> {
    let v: Value = serde_json::from_reader(resp.into_reader().take(max)).map_err(|e| ConsoleError::Invalid(e.to_string()))?;
    Ok(Titles::read(&v))
}

const WITHIN: Duration = Duration::from_secs(8);

impl Console {
    /// `GET /api/titles`. `known` : la version déjà gardée ; `Ok(None)` : la
    /// même. Une Station qui n'en montre pas (d'avant, ou refus) donne une
    /// liste vide, [`Titles::show`] faux.
    pub fn titles(&self, known: Option<&str>) -> Result<Option<Titles>, ConsoleError> {
        self.retry_on_refused_token(|| {
            let mut r = self.request("GET", "api/titles", WITHIN);
            if let Some(k) = known.filter(|k| !k.is_empty()) {
                r = r.set("If-None-Match", &format!("\"{k}\""));
            }
            match r.call() {
                Ok(resp) if resp.status() == 304 => Ok(None),
                Ok(resp) => list(resp, MAX_LIST).map(Some),
                Err(ureq::Error::Status(403 | 404 | 405, _)) => Ok(Some(Titles::default())),
                Err(e) => Err(self.failure(e)),
            }
        })
    }

    /// `POST /api/titles/{id}/open` : ouvrir ce titre pendant la session de cet
    /// appareil. Refusé, ou Station d'avant : [`State::Unknown`].
    pub fn open_title(&self, id: &str, device_id: &str) -> Result<Option<Progress>, ConsoleError> {
        let path = format!("api/titles/{}/open", crate::console::path_segment(id));
        self.retry_on_refused_token(|| match self.request("POST", &path, WITHIN).send_json(json!({ "device_id": device_id })) {
            Ok(resp) => {
                let v: Value = serde_json::from_reader(resp.into_reader().take(64 * 1024)).map_err(|e| ConsoleError::Invalid(e.to_string()))?;
                Ok(progress(&v["title"]).ok().flatten())
            }
            Err(ureq::Error::Status(403..=409, _)) => Ok(Some(Progress { state: State::Unknown, launcher: None })),
            Err(e) => Err(self.failure(e)),
        })
    }

    /// `GET /api/titles/image/{name}` : JPEG ou PNG.
    pub fn title_image(&self, name: &str) -> Result<Vec<u8>, ConsoleError> {
        if !is_image(name) {
            return Err(ConsoleError::Invalid("image".into()));
        }
        self.retry_on_refused_token(|| self.request("GET", &format!("api/titles/image/{name}"), WITHIN).call().map_err(|e| self.failure(e)).and_then(image))
    }

    fn guest_call(&self, secret: &str, body: Value) -> Result<ureq::Response, ConsoleError> {
        self.request("POST", "api/share/titles", WITHIN).set("x-kybernow-guest", secret).send_json(body).map_err(|e| self.failure(e))
    }

    /// Les titres que l'hôte d'un partage laisse voir à cet invité ; il ne
    /// peut pas les lancer. Refus, ou Station d'avant : rien.
    pub fn guest_titles(&self, guest: &str, secret: &str) -> Result<Titles, ConsoleError> {
        match self.guest_call(secret, json!({ "guest": guest })) {
            Ok(resp) => list(resp, MAX_LIST),
            Err(ConsoleError::Http { status: 403..=405, .. }) => Ok(Titles::default()),
            Err(e) => Err(e),
        }
    }

    pub fn guest_title_image(&self, guest: &str, secret: &str, name: &str) -> Result<Vec<u8>, ConsoleError> {
        self.guest_call(secret, json!({ "guest": guest, "image": name })).and_then(image)
    }

    /// Les apps que l'hôte prête à cet ami (compte d'ami, ou compte KyberNow
    /// si cette console en a un) ; l'une d'elles peut accompagner la demande
    /// ([`crate::lend::BorrowRequest::title`]). La Station compte les essais :
    /// une fois par ouverture de la carte suffit.
    pub fn lend_titles(&self, login: &str, password: &str) -> Result<Titles, ConsoleError> {
        match self.request("POST", "api/lend/titles", WITHIN).send_json(json!({ "login": login, "password": password })) {
            Ok(resp) => list(resp, MAX_LENT),
            Err(ureq::Error::Status(403 | 404 | 405 | 503, _)) => Ok(Titles::default()),
            Err(e) => Err(self.failure(e)),
        }
    }

    /// Réglages (appareil de confiance) : `GET /api/computer/titles`.
    pub fn titles_settings(&self) -> Result<TitlesSettings, SettingsError> {
        self.computer_call("GET", "titles", None).map(|v| TitlesSettings::read(&v))
    }

    /// « Montrer les titres sur l'accueil ».
    pub fn set_titles_shown(&self, on: bool) -> Result<TitlesSettings, SettingsError> {
        self.computer_call("PUT", "titles", Some(&json!({ "show": on }))).map(|v| TitlesSettings::read(&v))
    }

    pub fn set_titles_guests(&self, guests: Guests) -> Result<TitlesSettings, SettingsError> {
        self.computer_call("PUT", "titles", Some(&json!({ "guests": guests.key() }))).map(|v| TitlesSettings::read(&v))
    }

    /// Un favori, un titre montré ou caché ; `None` : inchangé.
    pub fn set_title(&self, id: &str, favourite: Option<bool>, shown: Option<bool>) -> Result<TitlesSettings, SettingsError> {
        let mut body = json!({});
        for (key, value) in [("favourite", favourite), ("shown", shown)] {
            if let Some(v) = value {
                body[key] = json!(v);
            }
        }
        self.computer_call("PUT", &format!("titles/{}", crate::console::path_segment(id)), Some(&body)).map(|v| TitlesSettings::read(&v))
    }
}

// --- Sur l'appareil -------------------------------------------------------------

/// Les listes et les images gardées sur l'appareil, un dossier par ordinateur.
/// À ranger dans les données de l'app, jamais dans un dossier partagé ni une
/// sauvegarde en ligne.
pub struct Store {
    root: PathBuf,
    /// Tenu le temps d'écrire sur l'appareil, jamais pendant un appel au réseau.
    inner: Mutex<Inner>,
}

/// Les favoris d'un appareil qui n'est pas de confiance.
const FAVOURITES: &str = "favourites.json";

#[derive(Default)]
struct Inner {
    /// Les ordinateurs dont la copie se met à jour.
    syncing: HashSet<String>,
    /// Ce qui a changé ici pendant ce temps : la réponse en route ne vaut plus.
    turns: HashMap<String, u64>,
}

impl Inner {
    fn turn(&self, computer: &str) -> u64 {
        self.turns.get(computer).copied().unwrap_or(0)
    }

    fn pass(&mut self, computer: &str) {
        *self.turns.entry(computer.to_string()).or_default() += 1;
    }
}

/// Une mise à jour en cours, jusqu'à sa fin.
struct Syncing<'a>(&'a Store, &'a str);

impl Drop for Syncing<'_> {
    fn drop(&mut self) {
        self.0.lock().syncing.remove(self.1);
    }
}

/// Sessions ouvertes dans cette app, et pause demandée par elle.
static SESSIONS: AtomicUsize = AtomicUsize::new(0);
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Tenu par chaque session ([`crate::session::Session`]) tant qu'elle dure.
pub(crate) struct InSession(());

pub(crate) fn in_session() -> InSession {
    SESSIONS.fetch_add(1, Ordering::SeqCst);
    InSession(())
}

impl Drop for InSession {
    fn drop(&mut self) {
        SESSIONS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// L'app s'occupe d'autre chose (une partie sur une console, un appel
/// important) : aucune liste, aucune image jusqu'à `false`.
pub fn pause(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

/// `keep_going` de [`Store::sync`] : ni session, ni pause.
pub fn free() -> bool {
    SESSIONS.load(Ordering::SeqCst) == 0 && !PAUSED.load(Ordering::SeqCst)
}

/// Ce que [`Store::sync`] a changé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Synced {
    Same,
    /// La liste, ou des images : à redessiner.
    Changed,
    /// La Station n'en montre plus à cet appareil : tout est effacé.
    Gone,
}

impl Store {
    pub fn new(root: impl Into<PathBuf>) -> Store {
        Store { root: root.into(), inner: Mutex::default() }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `computer` : l'identifiant que l'app donne à cet ordinateur.
    fn dir(&self, computer: &str) -> PathBuf {
        let hash = Sha256::digest(computer.as_bytes());
        self.root.join(hash[..12].iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    /// La liste gardée, avec les favoris de cet appareil.
    pub fn load(&self, computer: &str) -> Option<Titles> {
        let dir = self.dir(computer);
        let mut t = Titles::read(&read_json(&dir.join("list.json"))?);
        if !t.can_change {
            let mine: BTreeMap<String, bool> = read_json(&dir.join(FAVOURITES)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            for x in &mut t.titles {
                x.favourite = mine.get(&x.id).copied().unwrap_or(x.favourite);
            }
            t.sort();
        }
        Some(t)
    }

    /// Le fichier d'une image, si elle est là.
    pub fn image(&self, computer: &str, name: &str) -> Option<PathBuf> {
        let path = self.dir(computer).join(is_image(name).then_some(name)?);
        path.is_file().then_some(path)
    }

    /// Après chaque `info` d'un ordinateur, hors du fil de l'interface : la
    /// liste si elle a changé, puis les images qui manquent, celles de la
    /// rangée d'abord. `keep_going` ([`free`]) : faux ne demande rien, ou arrête
    /// entre deux images (une session s'ouvre) ; la suite viendra au prochain
    /// appel.
    /// Aucun verrou n'est tenu pendant un appel au réseau : [`Self::forget`] et
    /// [`Self::set_favourite`] n'attendent jamais, et ce qu'ils changent n'est
    /// pas repris par une réponse partie avant eux.
    pub fn sync(&self, console: &Console, computer: &str, info: &Info, keep_going: &dyn Fn() -> bool) -> Result<Synced, ConsoleError> {
        let Some(now) = info.titles.as_ref().filter(|t| t.show) else {
            let mut s = self.lock();
            return Ok(if self.withdraw(&mut s, computer) { Synced::Gone } else { Synced::Same });
        };
        if !keep_going() {
            return Ok(Synced::Same);
        }
        let turn = {
            let mut s = self.lock();
            // Une mise à jour à la fois pour cet ordinateur.
            if !s.syncing.insert(computer.to_string()) {
                return Ok(Synced::Same);
            }
            s.turn(computer)
        };
        let _end = Syncing(self, computer);
        let mut known = self.load(computer);
        let mut changed = false;
        if known.as_ref().is_none_or(|k| k.version != now.version || k.reading)
            && let Some(fresh) = console.titles(known.as_ref().map(|k| k.version.as_str()))?
        {
            let mut s = self.lock();
            if s.turn(computer) != turn {
                return Ok(Synced::Same);
            }
            if !fresh.show {
                self.withdraw(&mut s, computer);
                return Ok(Synced::Gone);
            }
            changed = known.as_ref().is_none_or(|k| k.version != fresh.version);
            self.save(computer, &fresh);
            known = Some(fresh);
        }
        let Some(list) = known else { return Ok(Synced::Same) };
        let dir = self.dir(computer);
        let wanted: Vec<&str> = list.titles.iter().filter_map(|t| t.image.as_deref()).collect();
        let mut size = clean(&dir, &wanted);
        for name in &wanted {
            if dir.join(name).is_file() {
                continue;
            }
            if size >= MAX_STORED || !keep_going() {
                break;
            }
            match console.title_image(name) {
                Ok(bytes) => {
                    let s = self.lock();
                    if s.turn(computer) != turn {
                        break;
                    }
                    size += bytes.len() as u64;
                    changed |= write(&dir.join(name), &bytes);
                }
                // Partie entre-temps : la jaquette dessinée.
                Err(ConsoleError::Http { .. } | ConsoleError::Invalid(_)) => {}
                Err(e) if !changed => return Err(e),
                Err(_) => break,
            }
        }
        Ok(if changed { Synced::Changed } else { Synced::Same })
    }

    fn save(&self, computer: &str, t: &Titles) {
        write(&self.dir(computer).join("list.json"), t.to_wire().to_string().as_bytes());
    }

    /// Met un titre dans les favoris, ou l'en retire. Un appareil de confiance
    /// le change sur l'ordinateur, pour tous ; un autre, chez lui. Rend la
    /// nouvelle liste.
    pub fn set_favourite(&self, console: &Console, computer: &str, id: &str, on: bool) -> Result<Option<Titles>, SettingsError> {
        let Some(t) = self.load(computer) else { return Ok(None) };
        if t.can_change {
            console.set_title(id, Some(on), None)?;
        }
        let mut s = self.lock();
        // Oublié pendant l'appel ?
        let Some(mut t) = self.load(computer) else { return Ok(None) };
        if t.can_change {
            // Une liste demandée avant ce changement ne le défait pas.
            s.pass(computer);
            if let Some(x) = t.titles.iter_mut().find(|x| x.id == id) {
                x.favourite = on;
            }
            t.sort();
            // La version reste l'ancienne : la liste sera relue au prochain `info`.
            self.save(computer, &t);
        } else {
            let path = self.dir(computer).join(FAVOURITES);
            let mut mine: BTreeMap<String, bool> = read_json(&path).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            mine.insert(id.to_string(), on);
            write(&path, json!(mine).to_string().as_bytes());
        }
        Ok(self.load(computer))
    }

    /// L'ordinateur est retiré de l'app : sa liste, ses images et les favoris
    /// d'ici partent avec lui.
    pub fn forget(&self, computer: &str) {
        let mut s = self.lock();
        s.pass(computer);
        let _ = std::fs::remove_dir_all(self.dir(computer));
    }

    /// La Station ne montre plus de titres à cet appareil : la liste et les
    /// images partent. Ses favoris (des identifiants) restent, pour le jour où
    /// elle les montre de nouveau. Vrai s'il y avait une liste.
    fn withdraw(&self, s: &mut Inner, computer: &str) -> bool {
        let dir = self.dir(computer);
        let had = dir.join("list.json").is_file();
        if had {
            s.pass(computer);
        }
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.file_name() != FAVOURITES) {
            let _ = std::fs::remove_file(e.path());
        }
        // Reste s'il y a des favoris.
        let _ = std::fs::remove_dir(dir);
        had
    }

    /// Au démarrage : efface ce qui reste d'ordinateurs que l'app n'a plus.
    pub fn keep_only(&self, computers: &[&str]) {
        let mut s = self.lock();
        // Une réponse en route pour l'un d'eux ne le fait pas revenir.
        let leaving: Vec<String> = s.syncing.iter().filter(|c| !computers.contains(&c.as_str())).cloned().collect();
        leaving.iter().for_each(|c| s.pass(c));
        let kept: Vec<PathBuf> = computers.iter().map(|c| self.dir(c)).collect();
        for e in std::fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let path = e.path();
            let ours = path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.len() == 24 && n.bytes().all(|b| b.is_ascii_hexdigit()));
            if ours && path.is_dir() && !kept.contains(&path) {
                let _ = std::fs::remove_dir_all(path);
            }
        }
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(MAX_LIST).read_to_end(&mut bytes).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Écrit d'un bloc, pour le seul compte de l'appareil.
fn write(path: &Path, bytes: &[u8]) -> bool {
    let Some(dir) = path.parent() else { return false };
    let made = || -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes)?;
        std::fs::rename(&tmp, path)
    };
    made().inspect_err(|e| log::warn!("titres : copie de l'appareil pas écrite : {e}")).is_ok()
}

/// Retire les images que la liste ne nomme plus ; rend la place des autres.
fn clean(dir: &Path, wanted: &[&str]) -> u64 {
    let mut size = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if is_image(&name) && !wanted.contains(&name.as_str()) {
            let _ = std::fs::remove_file(e.path());
        } else if is_image(&name) {
            size += e.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    size
}

// --- Pour les ponts ---------------------------------------------------------------

/// L'accueil d'un ordinateur en JSON, textes compris : ce que les ponts
/// donnent aux apps qui ne sont pas en Rust. `shelf` : `hidden`, `reading`,
/// `empty` ou `ready` ; `when` et `drawn` pour chaque titre ; `path` : le
/// fichier de son image, si elle est là.
pub fn view_json(store: &Store, computer: &str, now: u64, utc_offset: i64, lang: Lang) -> Value {
    let list = store.load(computer);
    let shelf = shelf(list.as_ref(), usize::MAX);
    let kind = match shelf {
        Shelf::Hidden => "hidden",
        Shelf::Reading => "reading",
        Shelf::Empty => "empty",
        Shelf::Ready { .. } => "ready",
    };
    let t = list.unwrap_or_default();
    let titles: Vec<Value> = t
        .titles
        .iter()
        .map(|x| {
            let mut v = json!(x);
            v["path"] = json!(x.image.as_deref().and_then(|i| store.image(computer, i)));
            v["when"] = json!(opened_text(x.opened, now, utc_offset, lang));
            v["source_text"] = json!(x.source.text(lang));
            v["drawn"] = json!(drawn(&x.name));
            v
        })
        .collect();
    json!({
        "shelf": kind,
        "heading": t.heading(lang),
        "can_launch": t.can_launch,
        "resume": t.resume,
        "note": t.note(lang),
        "sources": t.sources().iter().map(|s| json!({ "key": s.key(), "text": s.text(lang) })).collect::<Vec<_>>(),
        "titles": titles,
    })
}

/// Les appels des ponts (Swift, Kotlin), un seul point d'entrée en JSON : `call`
/// et ses champs. Tous sont à faire hors du fil de l'interface, sauf `view`,
/// `search` et `text`, qui ne lisent que l'appareil.
///
/// | `call` | Champs | `value` |
/// |---|---|---|
/// | `open` | `root` : dossier privé de l'app | nul ; une fois, au démarrage |
/// | `sync` (console) | `computer` ; `info` si l'app vient de le lire | `same`, `changed`, `gone` |
/// | `pause` | `on` : rien n'est demandé tant qu'il est vrai (une session du cœur le fait seule) | nul |
/// | `view` | `computer`, `now`, `utc_offset` | [`view_json`] |
/// | `search` | `computer`, `query`, `source` | identifiants |
/// | `favourite` (console) | `computer`, `id`, `on`, `now`, `utc_offset` | [`view_json`] |
/// | `forget`, `keep_only` | `computer` ; `computers` | nul |
/// | `settings` (console) | rien, `show`, `guests`, ou `id` avec `favourite` ou `shown` | `guests`, `shown`, `list`, `notes` |
/// | `guest` (console) | `guest`, `secret` | la liste, images dans `data` |
/// | `lend` (console) | `login`, `password` | la liste, icônes dans `data` |
/// | `text` | `progress` (celui de `on_title`), `title`, `computer` | `text`, `problem`, `waiting` |
///
/// Réponse : `{"code": 0, "value"}`, ou `{"code": 1, "error", "kind"}` (`kind` :
/// celui de [`SettingsError::kind`]).
pub fn call_json(console: Option<&Console>, call: &str) -> String {
    let v: Value = serde_json::from_str(call).unwrap_or_default();
    match answer_call(console, &v) {
        Ok(value) => json!({ "code": 0, "value": value }).to_string(),
        Err((kind, error)) => json!({ "code": 1, "error": error, "kind": kind }).to_string(),
    }
}

static SHARED: Mutex<Option<std::sync::Arc<Store>>> = Mutex::new(None);

type CallError = (&'static str, String);

fn answer_call(console: Option<&Console>, v: &Value) -> Result<Value, CallError> {
    let lang = crate::i18n::current();
    let bad = |what: &str| ("invalid", format!("titres : {what}"));
    let field = |k: &'static str| text(v, k).ok_or_else(|| bad(k));
    let whole = |k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    let console = || console.ok_or_else(|| bad("console"));
    let shared = || SHARED.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or_else(|| bad("open"));
    let console_error = |e: ConsoleError| ("other", e.text(lang));
    let settings_error = |e: SettingsError| (e.kind(), e.text(lang));
    let view = |s: &Store, computer: &str| view_json(s, computer, whole("now").max(0) as u64, whole("utc_offset"), lang);
    Ok(match text(v, "call").unwrap_or_default() {
        "open" => {
            *SHARED.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new(Store::new(field("root")?)));
            Value::Null
        }
        "sync" => {
            let info: Info = match v.get("info") {
                Some(i) => serde_json::from_value(i.clone()).map_err(|_| bad("info"))?,
                None => console()?.info().map_err(console_error)?,
            };
            match shared()?.sync(console()?, field("computer")?, &info, &free).map_err(console_error)? {
                Synced::Same => json!("same"),
                Synced::Changed => json!("changed"),
                Synced::Gone => json!("gone"),
            }
        }
        "pause" => {
            pause(yes(v, "on"));
            Value::Null
        }
        "view" => view(&*shared()?, field("computer")?),
        "search" => {
            let t = shared()?.load(field("computer")?).unwrap_or_default();
            let source = text(v, "source").and_then(Source::parse);
            json!(t.search(text(v, "query").unwrap_or_default(), source, lang).iter().map(|x| &x.id).collect::<Vec<_>>())
        }
        "favourite" => {
            let (s, computer) = (shared()?, field("computer")?);
            s.set_favourite(console()?, computer, field("id")?, yes(v, "on")).map_err(settings_error)?;
            view(&s, computer)
        }
        "forget" => {
            shared()?.forget(field("computer")?);
            Value::Null
        }
        "keep_only" => {
            let kept: Vec<&str> = v["computers"].as_array().ok_or_else(|| bad("computers"))?.iter().filter_map(Value::as_str).collect();
            shared()?.keep_only(&kept);
            Value::Null
        }
        "settings" => {
            let c = console()?;
            let flag = |k: &str| v.get(k).and_then(Value::as_bool);
            let s = match (text(v, "id"), flag("show"), text(v, "guests")) {
                (Some(id), ..) => c.set_title(id, flag("favourite"), flag("shown")),
                (None, Some(on), _) => c.set_titles_shown(on),
                (None, None, Some(g)) => c.set_titles_guests(Guests::parse(g)),
                (None, None, None) => c.titles_settings(),
            }
            .map_err(settings_error)?;
            json!({ "guests": s.guests, "shown": s.shown(), "list": s.list, "notes": s.notes(lang) })
        }
        "guest" => {
            let (c, guest, secret) = (console()?, field("guest")?, field("secret")?);
            let mut t = c.guest_titles(guest, secret).map_err(console_error)?;
            use base64::Engine;
            for x in t.titles.iter_mut().take(24) {
                let image = x.image.as_deref().and_then(|i| c.guest_title_image(guest, secret, i).ok());
                x.data = image.map(|b| base64::engine::general_purpose::STANDARD.encode(b));
            }
            json!(t)
        }
        "lend" => json!(console()?.lend_titles(text(v, "login").unwrap_or_default(), text(v, "password").unwrap_or_default()).map_err(console_error)?),
        "text" => {
            let p = progress(&v["progress"]).ok().flatten().ok_or_else(|| bad("progress"))?;
            p.view_json(field("title")?, field("computer")?, lang)
        }
        _ => return Err(bad("call")),
    })
}

impl Progress {
    /// Pour le rappel des ponts (`on_title`).
    pub fn to_json(&self) -> Value {
        json!({ "state": self.state, "launcher": self.launcher })
    }

    fn view_json(&self, title: &str, computer: &str, lang: Lang) -> Value {
        json!({ "text": self.text(title, computer, lang), "problem": self.state.is_problem(), "waiting": self.state.is_waiting() })
    }
}

#[cfg(test)]
#[path = "titles_tests.rs"]
mod tests;
