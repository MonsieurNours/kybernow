//! « Votre ordinateur » et « Réglages de l'app » : ce que l'app en dit, et leur cadre sur un ordinateur (le menu, la page, les
//! lignes). La liste des réglages est une donnée ([`Section`], [`Row`]) : l'app dit lesquels existent, leur valeur, ce qui est
//! impossible et pourquoi ; les mots viennent du catalogue, par la clé du réglage. Les mêmes données servent à la télé
//! ([`super::reglages_tele`]), à la console portable et au boîtier ([`super::reglages_salon`]).

use super::accueil::{Computer, State, Title};
use kybernow_rules::titles::plain;
use super::dispo::{self, Fonction};
use super::{Tint, bt, btv, petit, picto, picto_c, repere, symbol, voyant, when, window_bar};
use crate::cristal::Html;
use crate::html;
use crate::textes::{fill, list, maybe, tx, txv};

// MARK: Ce que l'app dit

/// Où vaut une rubrique : ici seulement, sur l'ordinateur, ou dans l'app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    Device,
    Computer,
    App,
}

/// Une rubrique. Sa clé est stable : `image`, `son`, `veille`, `comptes`…
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    pub key: &'static str,
    pub icon: &'static str,
    pub scope: Scope,
    pub rows: Vec<Row>,
    /// À la place du catalogue ; puis, sur une console et un boîtier, l'état en un mot, à surveiller ou non, et la phrase en
    /// tête de page.
    pub name: Option<String>,
    pub told: Option<String>,
    pub warn: bool,
    pub help: Option<String>,
}

/// Un réglage. Sa clé est stable (`voies`, `micro`…) : c'est elle que l'app reçoit, et celle de ses textes au catalogue
/// (`settings.setting.<clé>`, `settings.value.<clé>`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub key: &'static str,
    pub control: Control,
    /// À la place du catalogue : un réglage propre à une plateforme, ou un texte qui change.
    pub name: Option<String>,
    pub help: Option<String>,
    /// Sans effet pour l'instant : la ligne reste, estompée.
    pub off: bool,
    /// Ne s'applique qu'à la prochaine connexion.
    pub next: bool,
    /// Le pictogramme d'une action, sur une console et un boîtier.
    pub icon: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Control {
    /// Une ligne dont le contenu se dessine à part (chemin de l'image, titres, comptes…), ou qui se lit seulement.
    #[default]
    None,
    Switch(bool),
    /// `values` vide : les mots du catalogue. `off` : ce qui est impossible ici, et pourquoi.
    Choice { on: usize, values: Vec<String>, off: Vec<(usize, String)> },
    /// Un curseur : la netteté (0 à 100), le débit (en Mbit/s, jusqu'à `max`).
    Slider { at: u32, max: u32 },
    /// Des boutons ; `busy` : celui qui travaille. `names` vide : ceux du catalogue.
    Action { names: Vec<String>, busy: Option<usize> },
    /// Un choix fait ailleurs : il se lit.
    Fixed(String),
    /// Un mot à écrire : un prénom, un dossier, une adresse.
    Text(String),
}

impl Row {
    pub fn new(key: &'static str) -> Row {
        Row { key, ..Row::default() }
    }
    pub fn switch(key: &'static str, on: bool) -> Row {
        Row { key, control: Control::Switch(on), ..Row::default() }
    }
    pub fn choice(key: &'static str, on: usize) -> Row {
        Row { key, control: Control::Choice { on, values: Vec::new(), off: Vec::new() }, ..Row::default() }
    }
    pub fn action(key: &'static str) -> Row {
        Row { key, control: Control::Action { names: Vec::new(), busy: None }, ..Row::default() }
    }
    pub fn text(key: &'static str, now: impl Into<String>) -> Row {
        Row { key, control: Control::Text(now.into()), ..Row::default() }
    }
    pub fn fixed(key: &'static str, now: impl Into<String>) -> Row {
        Row { key, control: Control::Fixed(now.into()), ..Row::default() }
    }
    pub fn slider(key: &'static str, at: u32, max: u32) -> Row {
        Row { key, control: Control::Slider { at, max }, ..Row::default() }
    }
    /// Un réglage que les maquettes n'ont pas : ses mots viennent de l'app.
    pub fn named(self, name: impl Into<String>, help: impl Into<String>) -> Row {
        Row { name: Some(name.into()), help: Some(help.into()), ..self }
    }
    pub fn values(mut self, v: Vec<String>) -> Row {
        match &mut self.control { Control::Choice { values, .. } => *values = v, Control::Action { names, .. } => *names = v, _ => {} }
        self
    }
    pub fn refuse(mut self, i: usize, why: impl Into<String>) -> Row {
        if let Control::Choice { off, .. } = &mut self.control { off.push((i, why.into())) }
        self
    }
    pub fn icon(self, icon: &'static str) -> Row {
        Row { icon, ..self }
    }
    /// Une aide à la place de celle du catalogue, quand il y en a une.
    pub fn said(mut self, help: Option<&str>) -> Row {
        self.help = help.map(Into::into).or(self.help);
        self
    }
    pub fn off(self, off: bool) -> Row {
        Row { off, ..self }
    }
    pub fn next(self) -> Row {
        Row { next: true, ..self }
    }
    /// La valeur, en nombre : le choix, 0 ou 1, la place du curseur.
    pub fn at(&self) -> usize {
        match &self.control { Control::Switch(b) => *b as usize, Control::Choice { on, .. } => *on, Control::Slider { at, .. } => *at as usize, _ => 0 }
    }
    /// Pose une valeur, telle qu'elle vient d'être choisie.
    pub fn set(&mut self, v: usize) {
        match &mut self.control { Control::Switch(b) => *b = v != 0, Control::Choice { on, .. } => *on = v, Control::Slider { at, .. } => *at = v as u32, _ => {} }
    }
    pub fn why_not(&self, i: usize) -> Option<&str> {
        match &self.control { Control::Choice { off, .. } => off.iter().find(|o| o.0 == i).map(|o| o.1.as_str()), _ => None }
    }
    /// Les mots des choix, ou des boutons.
    pub fn words(&self) -> Vec<String> {
        let own = |l: Vec<&'static str>| l.into_iter().map(String::from).collect::<Vec<String>>();
        match &self.control {
            Control::Choice { values, .. } if !values.is_empty() => values.clone(),
            Control::Choice { .. } if self.key == "codec" => own(vec!["Auto", "HEVC", "H.264", "AV1", "PyroWave"]),
            Control::Choice { .. } if self.key == "profil" => own(list("settings.profils.noms")),
            Control::Choice { .. } if self.key == "ouvrir" => own(list("settings.apps.liste")),
            Control::Choice { .. } if maybe(&format!("settings.value.{}.0", self.key)).is_some() => own(list(&format!("settings.value.{}", self.key))),
            Control::Choice { .. } => own(list(&format!("settings.tv.value.{}", self.key))),
            Control::Action { names, .. } if !names.is_empty() => names.clone(),
            Control::Action { .. } => own(["label", "done"].iter().filter_map(|k| maybe(&format!("settings.button.{}.{k}", self.key))).collect()),
            _ => Vec::new(),
        }
    }
    /// Le nom du réglage, et ce qu'il change.
    pub fn label(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.word("label").into())
    }
    pub fn told(&self) -> String {
        self.help.clone().unwrap_or_else(|| self.word("help").into())
    }
    fn word(&self, what: &str) -> &'static str {
        if self.key == "profil" { return tx("settings.tv.profile") }
        let k = format!("settings.setting.{}.{what}", self.key);
        maybe(&k).or_else(|| maybe(&format!("settings.tv.setting.{}.{what}", self.key))).unwrap_or_else(|| tx(&k))
    }
}

/// Un réglage dont la fonction attend encore son moteur ne se montre pas ([`dispo`]).
pub fn ready(key: &str) -> bool {
    match key {
        "directe" => dispo::has(Fonction::ConnexionDirecte),
        "manette" => dispo::has(Fonction::ManetteVue),
        "agrandir" | "nettete" => dispo::has(Fonction::Agrandissement),
        "titres" | "catalogue" | "titresinv" | "titrespret" => dispo::has(Fonction::Titres),
        _ => true,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Codec {
    #[default]
    Hevc,
    H264,
    Av1,
    PyroWave,
}

impl Codec {
    pub fn name(self) -> &'static str {
        match self { Codec::Hevc => "HEVC", Codec::H264 => "H.264", Codec::Av1 => "AV1", Codec::PyroWave => "PyroWave" }
    }
}

/// Par où passe l'image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Net {
    #[default]
    Wifi,
    Cable,
    Relay,
}

/// L'image telle que les réglages la donnent, calculée par le cœur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Image {
    pub codec: Codec,
    pub mbps: u32,
    /// Celui que le profil choisirait.
    pub auto_mbps: u32,
    /// 0 : standard, 1 : texte net, 2 : HDR.
    pub colours: usize,
    /// 0 : rapide, 1 : fiable.
    pub transport: usize,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// La définition suit la fenêtre.
    pub window: bool,
}

/// Ce qu'un profil choisit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Choice {
    pub codec: Codec,
    pub mbps: u32,
    pub colours: usize,
    pub transport: usize,
}

/// La rubrique Image d'un ordinateur.
#[derive(Clone, Debug, Default)]
pub struct Picture {
    /// Le profil dont on part, et combien de réglages s'en écartent.
    pub profile: usize,
    pub changed: usize,
    /// Ce que choisit chaque profil ; `None` : à tester d'abord (Auto).
    pub profiles: [Option<Choice>; 4],
    pub now: Image,
    /// Le format, le débit ont été choisis à la main.
    pub codec_by_hand: bool,
    pub mbps_by_hand: bool,
    pub net: Net,
    /// Ce que ce réseau a tenu au dernier test, et sa date ; sinon, jamais mesuré.
    pub limit: Option<(u32, String)>,
    /// L'écran de cet appareil.
    pub screen: (u32, u32, u32),
    pub custom: (u32, u32),
    /// L'ordinateur sait encoder PyroWave.
    pub pyrowave: bool,
    /// L'image qui sert d'exemple dans la comparaison (la dernière vue de cet ordinateur).
    pub sample: Option<String>,
}

/// Le chemin de l'image aujourd'hui.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Path {
    #[default]
    Local,
    Far,
    Relay,
}

/// La dernière session, mesurée.
#[derive(Clone, Debug, Default)]
pub struct Last {
    /// « Hier, 42 min »
    pub when: String,
    pub median: f32,
    pub p95: f32,
    /// Capture, encodage, envoi, réseau, décodage, affichage, en millisecondes.
    pub steps: [f32; 6],
}

/// Où en est un réveil essayé.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rising {
    #[default]
    Rest,
    Sending,
    Waiting,
    Silent,
    Online,
}

/// Le réveil d'un ordinateur par un autre.
#[derive(Clone, Debug, Default)]
pub struct Wake {
    pub state: Rising,
    /// Celui qui dort, et celui qui peut l'appeler.
    pub who: String,
    pub who_id: String,
    pub by: Option<(String, String)>,
    /// La phrase du cœur, à la place de celle du catalogue.
    pub said: Option<String>,
}

/// Ce qui s'ouvre au début d'une session, pour un appareil.
#[derive(Clone, Debug, Default)]
pub struct Launch {
    /// `laptop`, `tv`, `tablet`, `phone` : aussi le nom de son pictogramme.
    pub kind: String,
    pub name: String,
    /// Cet appareil.
    pub mine: bool,
    pub app: usize,
    /// Une autre app que celles proposées d'abord.
    pub other: Option<String>,
    pub close: bool,
    pub not_desktop: bool,
}

/// Un titre trouvé sur l'ordinateur.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub title: Title,
    /// `steam`, `epic`, `gog`, `ubisoft`, `app`.
    pub source: String,
    pub shown: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Guest {
    pub name: String,
    pub detail: String,
    pub role: usize,
}

/// Le partage en cours.
#[derive(Clone, Debug, Default)]
pub struct Sharing {
    pub code: String,
    pub copied: bool,
    /// Qui demande à entrer : le titre et le détail.
    pub request: Option<(String, String)>,
    pub guests: Vec<Guest>,
}

#[derive(Clone, Debug, Default)]
pub struct Loan {
    /// Prêté : la phrase, et ce qui se passe si on le reprend.
    pub lent: Option<(String, String)>,
    pub apps: Vec<String>,
    /// Ce que l'on peut encore ajouter.
    pub more: Vec<String>,
    /// Le créneau de chaque jour, de lundi à dimanche : qui, de quelle heure à quelle heure.
    pub week: [Option<(String, u8, u8)>; 7],
}

#[derive(Clone, Debug, Default)]
pub struct Video {
    pub id: String,
    pub when: String,
    pub detail: String,
    pub picture: Option<String>,
}

/// La mise à jour d'une Station.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    #[default]
    UpToDate,
    Checking,
    Ready(String),
    Running,
}

/// Ce que la vitrine ajoute pour jouer les maquettes : jamais rempli par l'app.
#[derive(Clone, Debug, Default)]
pub struct Demo {
    pub network: Option<Html>,
    pub trust: Option<Html>,
    pub wake: Option<String>,
    pub test: Option<String>,
}

/// L'image que donnerait un réglage (`codec`, `profil`, `debit`…) à cette valeur : la télé la montre avant de valider.
#[derive(Clone, Default)]
pub struct Preview(pub Option<std::rc::Rc<dyn Fn(&ComputerSettings, &str, usize) -> Image>>);

impl std::fmt::Debug for Preview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Preview(oui)" } else { "Preview(non)" })
    }
}
impl Preview {
    pub fn image(&self, s: &ComputerSettings, key: &str, value: usize) -> Image {
        self.0.as_ref().map_or(s.picture.now, |f| f(s, key, value))
    }
}

/// Les réglages d'un ordinateur.
#[derive(Clone, Debug, Default)]
pub struct ComputerSettings {
    pub sections: Vec<Section>,
    /// Les variables des textes : `personne`, `place`, `version`…
    pub vars: Vec<(&'static str, String)>,
    /// Cet appareil peut régler l'ordinateur ; sinon, ce qu'on lui dit (titre, texte) à la place du catalogue, et les rubriques
    /// ouvertes quand même.
    pub trusted: bool,
    pub closed: Option<(String, String)>,
    pub open_anyway: Vec<&'static str>,
    pub picture: Picture,
    pub path: Path,
    /// Le relais par lequel l'image passe, ou passerait.
    pub relay: String,
    /// Admin permet la connexion directe hors de chez soi.
    pub direct_allowed: bool,
    /// L'allumer d'ici l'autorise pour tous les appareils ajoutés.
    pub direct_for_all: bool,
    pub last: Option<Last>,
    /// Le pilote de manette est là : les jeux peuvent voir une DualSense. `None` : l'ordinateur ne l'a pas dit.
    pub pad_driver: Option<bool>,
    /// Sans lui, il s'installe depuis Admin (Windows).
    pub pad_driver_installs: bool,
    /// Il peut réveiller un voisin qui dort ; ou il dort, et un voisin peut l'appeler.
    pub neighbour: Option<Wake>,
    pub asleep: Option<Wake>,
    pub launches: Vec<Launch>,
    /// Les apps que « Choisir une app… » propose ; vide : les titres trouvés.
    pub choices: Vec<String>,
    pub found: Vec<Found>,
    pub sharing: Option<Sharing>,
    pub loan: Loan,
    pub videos: Vec<Video>,
    pub update: Update,
    /// La version de sa Station, et celle de cette app.
    pub versions: (String, String),
    /// Système, carte graphique, adresse, empreinte.
    pub facts: [String; 4],
    /// D'autres lignes de sa fiche ; et pourquoi il ne se retire pas d'ici.
    pub more_facts: Vec<(String, String)>,
    pub kept: Option<String>,
    /// Télé : l'image qu'un choix donnerait, calculée par le cœur.
    pub preview: Preview,
    pub demo: Demo,
}

#[derive(Clone, Debug, Default)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub mail: String,
    pub relay: String,
    /// Connecté par son entreprise.
    pub sso: bool,
    pub tint: Tint,
}

#[derive(Clone, Debug, Default)]
pub struct Console {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub paired: bool,
}

/// Les réglages de l'app.
#[derive(Clone, Debug, Default)]
pub struct AppSettings {
    pub sections: Vec<Section>,
    pub vars: Vec<(&'static str, String)>,
    /// « Ce Mac », « Cet ordinateur », « Cette télé » ; puis dans une phrase, « ce Mac ».
    pub device: String,
    pub device_inline: String,
    /// Le pictogramme de cet appareil.
    pub device_icon: &'static str,
    pub accounts: Vec<Account>,
    pub usual_relay: String,
    pub relay: RelayCheck,
    /// Sa puce et son écran, puis chaque format et comment il se décode.
    pub chip: String,
    pub display: String,
    pub decodes: Vec<(String, String)>,
    pub hdr: String,
    /// Les raccourcis : la touche, ce qu'elle fait ; et la phrase qui les précède.
    pub shortcuts: Vec<(String, String)>,
    pub shortcuts_lead: String,
    pub psn: Vec<(String, String)>,
    pub consoles: Vec<Console>,
    /// « 0.90 · macOS 26 »
    pub version: String,
    pub up_to_date: bool,
    /// Télé : ce qu'elle sait faire.
    pub facts: Vec<(String, String)>,
}

/// L'adresse d'un relais, tapée et vérifiée.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RelayCheck {
    #[default]
    None,
    Wrong,
    Found,
}

// MARK: Ce que montre la page

/// L'état de la page elle-même : rien qui regarde l'app.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub app: bool,
    /// La rubrique ouverte (`fiche` : l'ordinateur).
    pub section: String,
    pub query: String,
    /// Le badge de l'appareil de confiance est ouvert, ou se referme.
    pub badge: Option<(f64, bool)>,
    /// Une question attend sa réponse : `pc`, `c0`, `v1`.
    pub confirm: Option<String>,
    /// Le réglage que la recherche vient de trouver.
    pub aimed: Option<(String, f64)>,
    /// L'appareil dont on règle les apps.
    pub device: usize,
    /// L'origine des titres montrés ; tous les titres sont dépliés.
    pub source: Option<String>,
    pub every_title: bool,
    pub relay_open: bool,
    pub relay_text: String,
    pub pad_open: bool,
    /// Comparaison : 0 le jeu, 1 le texte ; où passe la coupe, dans chacune des deux vitres.
    pub view: usize,
    pub cut: [f32; 2],
    pub menu: Option<Menu>,
    /// Enregistré : on le dit, puis on ne le dit plus.
    pub saved: Option<bool>,
    /// Le nom de l'ordinateur, la définition, en train de s'écrire.
    pub typing: Option<(&'static str, String)>,
    /// Le débit que le doigt tient encore.
    pub test: Option<Test>,
}

/// Un menu déroulant, né de sa commande.
#[derive(Clone, Debug, Default)]
pub struct Menu {
    /// `role|0`, `autre`, `ajapp`.
    pub of: String,
    pub words: Vec<String>,
    pub on: Option<usize>,
    /// Sa place dans la page : gauche, haut, largeur au moins.
    pub at: [f32; 3],
    pub since: f64,
    pub closing: bool,
}

/// Le test du profil Auto.
#[derive(Clone, Debug, Default)]
pub struct Test {
    /// L'étape en cours ; 5 : fini.
    pub at: usize,
    /// Ce que chaque étape a mesuré.
    pub measured: Vec<String>,
    /// Ce qui est proposé : le réglage, la valeur, pourquoi.
    pub offer: Vec<(String, String, String)>,
    pub since: f64,
    pub closing: bool,
    /// La proposition est arrivée.
    pub turned: Option<f64>,
}

/// Tout ce qu'il faut pour dessiner la page.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub who: &'a Computer,
    pub set: &'a ComputerSettings,
    pub own: &'a AppSettings,
    pub on: &'a Shown,
}

/// Le côté d'une rubrique, dessiné : les deux moitiés du symbole.
pub fn side(computer: bool) -> Html {
    const A: &str = "M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z";
    const B: &str = "M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z";
    html!("<svg class=\"o-por\" viewBox=\"-1 -1 50 50\"><path class=\"{}\" d=\"{}\"></path><path class=\"{}\" d=\"{}\"></path></svg>", if computer { "on1" } else { "" }, A, if computer { "" } else { "on2" }, B)
}

/// « 2 350 », « 2,350 » ; « 8,9 » ; « 40 % ».
pub fn thousands(n: u32) -> String {
    if n < 1000 { return n.to_string() }
    format!("{}{}{:03}", n / 1000, if crate::i18n::english() { ',' } else { '\u{202f}' }, n % 1000)
}
pub fn decimal(v: f32) -> String {
    let t = format!("{v:.1}");
    let t = t.strip_suffix(".0").map(String::from).unwrap_or(t);
    if crate::i18n::english() { t } else { t.replace('.', ",") }
}
pub fn percent(n: u32) -> String {
    if crate::i18n::english() { format!("{n}%") } else { format!("{n}\u{a0}%") }
}

pub(super) fn attr(on: bool, a: &'static str) -> Html {
    if on { Html(a.into()) } else { Html::default() }
}

/// Un interrupteur.
pub(super) fn toggle(name: &str, on: bool, key: &str) -> Html {
    html!("<button class=\"inter\" role=\"switch\" aria-checked=\"{}\" aria-label=\"{}\" data-a=\"bascule\" data-v=\"{}\"><i></i></button>", on, name, key)
}

/// Des choix côte à côte. `order` : dans quel ordre les montrer.
pub(super) fn segments(key: &str, words: &[String], on: usize, off: &[(usize, String)], name: &str, order: &[usize]) -> Html {
    let l: Vec<Html> = order.iter().filter(|k| **k < words.len()).map(|k| {
        html!("<button role=\"radio\" aria-checked=\"{}\" {} data-a=\"val\" data-v=\"{}|{}\">{}</button>", *k == on, attr(off.iter().any(|o| o.0 == *k), "aria-disabled=\"true\""), key, k, words[*k])
    }).collect();
    html!("<div class=\"choix\" role=\"radiogroup\" aria-label=\"{}\">{}</div>", name, l)
}

pub(super) fn heading(t: &str) -> Html {
    html!("<h3 class=\"rg-gt\">{}</h3>", t)
}

/// Ce qu'une ligne a de plus qu'une ligne ordinaire.
#[derive(Default)]
pub(super) struct More {
    pub control: Option<Html>,
    pub help: Option<String>,
    pub after: Option<Html>,
    pub large: Option<bool>,
    pub off: bool,
}

impl<'a> View<'a> {
    pub fn sections(&self) -> &'a [Section] {
        if self.on.app { &self.own.sections } else { &self.set.sections }
    }
    pub fn section(&self, key: &str) -> Option<&'a Section> {
        self.sections().iter().find(|s| s.key == key)
    }
    pub fn find(&self, key: &str) -> Option<&'a Row> {
        self.sections().iter().flat_map(|s| &s.rows).find(|r| r.key == key)
    }
    /// La valeur d'un réglage de cette page.
    pub fn at(&self, key: &str) -> usize {
        self.find(key).map_or(0, Row::at)
    }
    /// Un texte, avec les noms de cet ordinateur et de cet appareil.
    pub fn say(&self, t: &str) -> String {
        self.say_with(t, &[])
    }
    pub fn say_with(&self, t: &str, more: &[(&str, &str)]) -> String {
        if !t.contains('{') { return t.into() }
        let (w, h, hz) = self.set.picture.screen;
        let (w, h, hz) = (w.to_string(), h.to_string(), hz.to_string());
        let vars = if self.on.app { &self.own.vars } else { &self.set.vars };
        let mut v: Vec<(&str, &str)> = more.to_vec();
        v.extend([("n", self.who.name.as_str()), ("moi", &self.own.device), ("lemoi", &self.own.device_inline), ("l", &w), ("h", &h), ("hz", &hz)]);
        v.extend(vars.iter().map(|(k, v)| (*k, v.as_str())));
        fill(t, &v)
    }
    pub(super) fn off(&self) -> bool {
        self.who.state.dark()
    }
    /// Pourquoi une rubrique est fermée : l'ordinateur est éteint, ou cet appareil n'a pas ce droit. La veille reste ouverte
    /// quand l'ordinateur dort : c'est de là qu'on le réveille.
    pub fn locked(&self, s: &Section) -> Option<&'static str> {
        if s.scope != Scope::Computer { return None }
        if self.off() { (s.key != "veille").then_some("hors") } else if !self.set.trusted && !self.set.open_anyway.contains(&s.key) { Some("manque") } else { None }
    }
    pub fn title_of(&self, key: &str) -> String {
        if key == "appareil" { return self.own.device.clone() }
        self.say(tx(&format!("settings.section.{key}.title")))
    }

    // MARK: Une ligne

    pub(super) fn row(&self, r: &Row, o: More) -> Html {
        let (name, busy) = (self.say(&r.label()), match &r.control { Control::Action { busy, .. } => *busy, _ => None });
        let words = r.words();
        let control = o.control.unwrap_or_else(|| match &r.control {
            Control::Switch(on) => html!("<span class=\"o-etat\">{}</span>{}", tx(if *on { "settings.yes" } else { "settings.no" }), toggle(&name, *on, r.key)),
            Control::Choice { on, off, .. } => segments(r.key, &words, *on, off, &name, &(0..words.len()).collect::<Vec<_>>()),
            Control::Action { .. } => {
                let l: Vec<Html> = words.iter().enumerate().map(|(i, w)| {
                    let now = if busy == Some(i) { tx(match r.key { "essai" => "settings.button.essaiEn.label", "relance" => "settings.stationUpdate.redemarre", _ => "settings.stationUpdate.cherche" }).to_string() } else { self.say(w) };
                    btv(&now, "fait", &format!("{}|{i}", r.key), "pt", "")
                }).collect();
                html!("{}", l)
            }
            Control::Fixed(t) => html!("<span class=\"o-etat\">{}</span>", t),
            Control::Text(t) => {
                let now = match &self.on.typing { Some((k, s)) if *k == r.key => s, _ => t };
                html!("<label class=\"champ rg-mot\"><input data-a=\"champ\" data-v=\"{}\" data-ch=\"{}\" data-valeur=\"{}\" aria-label=\"{}\"></label>", r.key, r.key, now, name)
            }
            _ => Html::default(),
        });
        let wide = matches!(r.control, Control::Choice { .. }) && words.iter().map(|w| w.encode_utf16().count()).sum::<usize>() > 30;
        let help = self.say(&o.help.unwrap_or_else(|| r.told()));
        html!(
            "<li class=\"rg-l {} {}\" data-l=\"{}\" data-k=\"{}\"><div class=\"rg-txt\"><h4>{}</h4><p>{}</p>{}</div><div class=\"rg-ctl\" {}>{}</div>{}</li>",
            if o.large.unwrap_or(wide) { "large" } else { "" },
            if self.on.aimed.as_ref().is_some_and(|a| a.0 == r.key) { "vise" } else { "" },
            r.key,
            r.key,
            name,
            help,
            when(r.next, || html!("<p class=\"rg-quand\">{}{}</p>", picto("horloge"), tx("settings.prochaine"))),
            attr(o.off || r.off, "inert=\"\""),
            control,
            o.after
        )
    }

    /// Les lignes d'une rubrique ; `special` dit ce que certaines ont de plus.
    pub(super) fn rows(&self, s: &Section, class: &str, mut special: impl FnMut(&Row) -> Option<More>) -> Html {
        let l: Vec<Html> = s.rows.iter().filter(|r| ready(r.key)).map(|r| { let m = special(r).unwrap_or_default(); self.row(r, m) }).collect();
        html!("<ul class=\"rg-ls {}\">{}</ul>", class, l)
    }

    // MARK: Le menu de gauche

    /// Les réglages qui répondent à la recherche, les plus proches d'abord : dans le nom, dans les mots des habitués, dans l'aide.
    pub fn hits(&self) -> Vec<(&'static str, &'static str)> {
        let q = plain(self.on.query.trim());
        let flat = |t: &str| plain(t).replace('’', "'");
        let mut l: Vec<(u8, &str, &str)> = Vec::new();
        for s in self.sections() {
            for r in s.rows.iter().filter(|r| ready(r.key)) {
                let name = flat(&r.label());
                let words = format!(" {} {}", maybe(&format!("settings.searchWords.{}", r.key)).unwrap_or(""), r.words().join(" "));
                let rank = if name.starts_with(&q) { 0 } else if name.contains(&q) { 1 } else if flat(&words).contains(&format!(" {}", q.replacen('+', " ", 1))) { 2 } else if flat(&r.told()).contains(&q) { 3 } else { continue };
                l.push((rank, s.key, r.key));
            }
        }
        l.sort_by_key(|h| h.0);
        l.truncate(11);
        l.into_iter().map(|h| (h.1, h.2)).collect()
    }

    fn nav(&self) -> Html {
        let q = self.on.query.trim();
        if !q.is_empty() {
            let l = self.hits();
            let said = match l.len() { 0 => txv("settings.vide", &[("q", q)]), 1 => tx("settings.trouve1").into(), n => txv("settings.trouves", &[("x", &n.to_string())]) };
            let l: Vec<Html> = l.iter().map(|(s, r)| html!("<li data-k=\"{}|{}\"><button data-a=\"aller\" data-v=\"{}|{}\"><b>{}</b><small>{}</small></button></li>", s, r, s, r, self.find(r).map_or(String::new(), |r| self.say(&r.label())), self.title_of(s))).collect();
            return html!("<p class=\"rg-nb\" role=\"status\">{}</p><ul class=\"rg-trouve\">{}</ul>", said, l);
        }
        let one = |s: &Section| html!(
            "<li data-k=\"{}\"><button data-a=\"rub\" data-v=\"{}\" {}>{}<span>{}</span>{}</button></li>",
            s.key, s.key, attr(s.key == self.on.section, "aria-current=\"page\""), picto(s.icon), self.title_of(s.key), self.locked(s).map(|_| picto_c("cadenas", "rg-cad"))
        );
        let group = |k: Scope| self.sections().iter().filter(|s| s.scope == k).map(one).collect::<Vec<Html>>();
        if self.on.app { return html!("{}<ul>{}</ul>", repere(), group(Scope::App)) }
        let half = |k: Scope| { let l = group(k); when(!l.is_empty(), || html!("<h2>{}<span>{}</span></h2><ul>{}</ul>", side(k == Scope::Computer), if k == Scope::Computer { &self.who.name } else { &self.own.device }, l)) };
        html!("{}{}{}", repere(), half(Scope::Device), half(Scope::Computer))
    }

    fn head(&self) -> Html {
        if self.on.app {
            return html!("<div class=\"rg-id\">{}<span><b>{}</b><small>{}</small></span></div>", symbol("link"), tx("settings.app.titre"), tx("settings.vautApp"));
        }
        let off = self.off();
        html!(
            "<button class=\"rg-id\" data-a=\"rub\" data-v=\"fiche\" {}>{}<span><b>{}</b><small>{}{}</small></span>{}</button>",
            attr(self.on.section == "fiche", "aria-current=\"page\""), petit(self.who.tint, !off), self.who.name, voyant(if off { "eteint" } else { "" }), if off { State::Offline.text() } else { self.who.os.clone() }, picto("suite")
        )
    }

    pub(super) fn lock(&self, why: &str) -> Html {
        let (title, text) = self.set.closed.clone().filter(|_| why == "manque").unwrap_or_else(|| (self.say(tx(&format!("settings.trust.{why}"))), self.say(tx(&format!("settings.trust.{why}T")))));
        html!(
            "<div class=\"rg-verrou\">{}<div><b>{}</b><p>{}</p></div>{}</div>",
            picto("cadenas"), title, text,
            when(why != "hors", || html!("{}{}", bt(tx("settings.admin"), "admin", "pt", ""), self.set.demo.trust.as_ref().map(|_| bt(tx("settings.trust.avec"), "droit", "nu pt", ""))))
        )
    }

    // MARK: La page

    fn sheet(&self) -> Html {
        let key = self.on.section.as_str();
        let s = self.section(key);
        let why = s.and_then(|s| self.locked(s));
        let on_computer = s.is_some_and(|s| s.scope == Scope::Computer);
        let scope = when(!self.on.app && s.is_some(), || html!("<span class=\"rg-pour\">{}{}</span>", side(on_computer), if on_computer { tx("settings.tousApp").to_string() } else { self.say(tx("settings.seulMoi")) }));
        let badge = when(on_computer && why.is_none() && self.set.trusted && !self.off(), || {
            let open = self.on.badge;
            let panel = open.map(|(t, closing)| html!(
                "<div class=\"dalle\" data-mouv=\"{}\" data-t=\"{}\" data-de=\"a=badge\"><b>{}</b><p>{}</p>{}{}</div>",
                if closing { "ferme" } else { "ouvre" }, t, tx("settings.trust.titre"), tx("settings.trust.texte"), self.set.demo.trust.as_ref(), when(!closing, front)
            ));
            html!("<div class=\"o-conf\"><button data-a=\"badge\" aria-expanded=\"{}\">{}<b>{}</b></button>{}</div>", open.is_some_and(|b| !b.1), picto("lend"), tx("settings.trust.badge"), panel)
        });
        let help = if key == "appareil" { tx("settings.section.appareil.help") } else { tx(&format!("settings.section.{key}.help")) };
        html!(
            "<header><h1>{}</h1>{}{}<p>{}</p></header>{}<div class=\"rg-corps\" {}>{}</div>",
            self.title_of(key), scope, badge, self.say(help), why.map(|w| self.lock(w)), attr(why.is_some(), "inert=\"\""), self.body(key, s)
        )
    }

    fn menu(&self) -> Option<Html> {
        let m = self.on.menu.as_ref()?;
        let l: Vec<Html> = m.words.iter().enumerate().map(|(i, w)| html!("<button role=\"menuitemradio\" aria-checked=\"{}\" tabindex=\"-1\" data-a=\"pris\" data-v=\"{}\"><span>{}</span>{}</button>", m.on == Some(i), i, w, when(m.on == Some(i), || picto("ok")))).collect();
        Some(html!(
            "<div class=\"rg-menu\" role=\"menu\" style=\"left:{}px;top:{}px;min-width:{}px\" data-mouv=\"{}\" data-t=\"{}\" data-de=\"{}\">{}{}</div>",
            m.at[0], m.at[1], m.at[2], if m.closing { "ferme" } else { "ouvre" }, m.since,
            format!("a={}", m.of), l, when(!m.closing, front)
        ))
    }

    /// La fenêtre entière. `turn` : la page vient de changer (son heure, en revenant), et ce qui s'efface.
    pub fn html(&self, turn: Option<(f64, bool, Html)>) -> Html {
        let q = self.on.query.trim();
        let (moves, ghost) = match &turn {
            Some((t, back, h)) => (
                html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\" data-items=\"{}\"", t, if *back { "-1" } else { "1" }, ENTERS),
                Some(html!("<div class=\"m-fantome\" data-mouv=\"fantome\" data-t=\"{}\" data-sens=\"{}\">{}</div>", t, if *back { "-1" } else { "1" }, h)),
            ),
            None => (Html::default(), None),
        };
        html!(
            "<div class=\"rg-ui\" {}>{}<aside class=\"rg-rail\"><div class=\"rg-hq\"><button class=\"o-ic\" data-a=\"retour\" aria-label=\"{}\">{}</button><label class=\"rg-q\">{}<input type=\"search\" data-a=\"cherche\" data-ch=\"q\" placeholder=\"{}\" data-valeur=\"{}\">{}</label></div><div class=\"rg-tete\">{}</div><nav class=\"m-groupe\" data-q=\"{}\">{}</nav>{}</aside><main class=\"rg-page\"><div class=\"rg-feuille\" {}>{}{}{}</div></main>{}</div>{}",
            attr(self.on.test.as_ref().is_some_and(|t| !t.closing), "data-derriere=\"\""),
            window_bar(),
            tx("settings.retour"), picto("retour"),
            picto("loupe"), tx("settings.chercheC"), self.on.query,
            when(!self.on.query.is_empty(), || html!("<button class=\"rg-x\" data-a=\"effacer\" aria-label=\"{}\"><svg viewBox=\"0 0 8 8\"><path d=\"M1 1l6 6M7 1L1 7\"></path></svg></button>", tx("settings.effacer"))),
            self.head(),
            if q.is_empty() { "" } else { "1" }, self.nav(),
            when(!self.on.app, || html!("<button class=\"rg-adm\" data-a=\"admin\">{}<span><b>{}</b><small>{}</small></span>{}</button>", picto("security"), tx("settings.admin"), tx("settings.adminT"), picto("biais"))),
            moves, self.sheet(), self.menu(), ghost,
            html!("<p class=\"o-dit {}\" role=\"status\">{}</p>", if self.on.saved == Some(true) { "la" } else { "" }, self.on.saved.map(|_| html!("{}{}", picto("ok"), tx("settings.saved")))),
            self.on.test.as_ref().map(|t| self.test(t))
        )
    }

    /// Ce que montre la page seule, sans son cadre : elle s'efface quand une autre arrive.
    pub fn leaving(&self) -> Html {
        self.sheet()
    }

    /// Une rubrique que l'on n'a pas dessinée à part : ses lignes, simplement.
    pub(super) fn plain_rows(&self, s: Option<&Section>) -> Html {
        s.map_or(Html::default(), |s| self.rows(s, "", |_| None))
    }
}

/// Ce qui entre quand on change de page.
const ENTERS: &str = "header,.rg-verrou,.rg-corps>:not(.rg-ls,.rg-deux,.rg-apps),.rg-corps>.rg-ls>li,.rg-deux>aside,.rg-deux>div>:not(.rg-ls),.rg-deux>div>.rg-ls>li,.rg-apps>*";

pub(super) fn front() -> Html {
    Html("<i class=\"m-front h\"></i>".into())
}
