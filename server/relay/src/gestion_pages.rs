//! Les pages de `/gestion`, version 0.90 : l'accueil et la carte du relais, les appareils, les
//! comptes, les équipes, le SSO, la version. Des fonctions pures : `crate::gestion` leur donne ce
//! qu'elles montrent. Sans script ni style en ligne ; la carte est un dessin SVG, ses ordinateurs
//! des liens.

use kybernow_tunnel::access::Right;

use crate::accounts::pages::console::web_label;
use crate::accounts::pages::{esc, pct};
use crate::pages::{Lang, notice_line, t};
use crate::ui::{self, Doc, Field, Gate, h, h_with};

/// Les pages, dans l'ordre du menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Devices,
    Accounts,
    Teams,
    Sso,
    Version,
}

impl Tab {
    pub fn path(self) -> &'static str {
        match self {
            Tab::Home => "/gestion",
            Tab::Devices => "/gestion/appareils",
            Tab::Accounts => "/gestion/comptes",
            Tab::Teams => "/gestion/equipes",
            Tab::Sso => "/gestion/sso",
            Tab::Version => "/gestion/version",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Home => "relay.admin.nav.home",
            Tab::Devices => "relay.admin.nav.devices",
            Tab::Accounts => "relay.admin.nav.accounts",
            Tab::Teams => "relay.admin.nav.teams",
            Tab::Sso => "relay.admin.nav.sso",
            Tab::Version => "relay.admin.nav.version",
        }
    }
}

/// Ce que toutes les pages savent de la requête.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub lang: Lang,
    pub csrf: &'a str,
    pub here: Tab,
    /// Les demandes en attente.
    pub pending: usize,
    /// Le relais a des comptes : « Comptes », « Équipes », « SSO ».
    pub accounts: bool,
    /// Entrée par un compte de `RELAY_MANAGERS`, pas par le mot de passe.
    pub by_account: bool,
}

impl Frame<'_> {
    fn k(&self, key: &str) -> String {
        h(self.lang, key)
    }

    fn tr(&self, fr: &str, en: &str) -> String {
        t(self.lang, fr, en)
    }

    fn q(&self) -> String {
        format!("?lang={}", self.lang.code())
    }

    fn href(&self, tab: Tab) -> String {
        format!("{}{}", tab.path(), self.q())
    }

    /// Un formulaire en POST vers `path`.
    fn form(&self, path: &str, fields: &[(&str, &str)], buttons: &str) -> String {
        let fields: String = fields.iter().map(|(n, v)| format!("<input type=\"hidden\" name=\"{n}\" value=\"{}\">", esc(v))).collect();
        format!("<form class=\"seul\" method=\"post\" action=\"{path}{}\"><input type=\"hidden\" name=\"csrf\" value=\"{}\">{fields}{buttons}</form>", self.q(), esc(self.csrf))
    }

    fn page(&self, title: &str, class: &str, body: &str) -> String {
        let tabs: &[Tab] = if self.accounts { &[Tab::Home, Tab::Devices, Tab::Accounts, Tab::Teams, Tab::Sso, Tab::Version] } else { &[Tab::Home, Tab::Devices, Tab::Version] };
        let nav: String = tabs
            .iter()
            .map(|tab| {
                let count = if *tab == Tab::Devices && self.pending > 0 {
                    format!("<em>{}<span class=\"sr\"> {}</span></em>", self.pending, self.tr("en attente", "pending"))
                } else {
                    String::new()
                };
                format!("<a href=\"{}\"{}>{}{count}</a>", self.href(*tab), if *tab == self.here { " aria-current=\"page\"" } else { "" }, self.k(tab.key()))
            })
            .collect();
        let out = if self.by_account {
            ui::link(&format!("/compte/ordinateurs{}", self.q()), "nu pt", "", &self.k("admin.features.cpt.retour"))
        } else {
            self.form("/gestion/deconnexion", &[], &ui::submit("nu pt", "", &self.tr("Se déconnecter", "Sign out"), ""))
        };
        let public = self.tr("La page publique du relais", "The relay’s public page");
        let inner = format!(
            "<div class=\"a-barre w-barre r-ges\"><a class=\"a-marq\" href=\"{}\">{}<span class=\"d2\">{}</span></a><nav aria-label=\"{}\">{nav}</nav><span class=\"r-moi w-sort\">{out}<a class=\"o-ic\" href=\"/{}\" title=\"{public}\" aria-label=\"{public}\">{}</a></span></div><main class=\"r-main\"><div class=\"r-int {class}\">{body}</div></main><footer class=\"w-bas\">{}</footer>",
            self.href(Tab::Home),
            ui::logo(),
            self.k("relay.admin.title"),
            self.k("relay.admin.title"),
            self.q(),
            ui::pic("biais"),
            ui::other_language(self.lang, self.here.path()),
        );
        ui::document(self.lang, Doc { title: &format!("{title} · KyberNow Share"), ..Doc::default() }, &inner)
    }

    /// Le titre d'une page : le titre, la phrase, ce qu'on y fait à droite.
    fn heading(&self, title_html: &str, text_html: &str, act: &str) -> String {
        let text = if text_html.is_empty() { String::new() } else { format!("<p class=\"d2\">{text_html}</p>") };
        let act = if act.is_empty() { String::new() } else { format!("<div>{act}</div>") };
        format!("<header class=\"a-tit\"><div><h1>{title_html}</h1>{text}</div>{act}</header>")
    }
}

// --- L'entrée ----------------------------------------------------------------------------

/// L'entrée par le mot de passe du gestionnaire ; `error` : HTML.
pub fn login(lang: Lang, accounts: bool, error: Option<&str>) -> String {
    let k = |key: &str| h(lang, key);
    let field = ui::field(&Field {
        id: "password",
        name: "password",
        label: &k("relay.pages.manager.managersPassword"),
        kind: "password",
        autocomplete: "current-password",
        attrs: "maxlength=\"256\"",
        error,
        focus: true,
        ..Field::default()
    });
    let account = if accounts {
        format!(
            "<p class=\"w-liens\"><span>{} {}</span></p>",
            k("relay.pages.manager.lookingForYourComputers"),
            ui::link(&format!("/compte/connexion?lang={}", lang.code()), "nu", "", &k("relay.forms.connexion.signInToYourAccount")),
        )
    } else {
        String::new()
    };
    let body = format!(
        "<form method=\"post\" action=\"/gestion/connexion?lang={}\"><div>{field}</div>{}</form>{account}",
        lang.code(),
        ui::submit("pr gr", "", &k("relay.pages.manager.openTheManagementPage"), ""),
    );
    // Les maquettes disent « dans son fichier .env » : il est dans `config/gestion`, et la page dit vrai.
    let lead = t(
        lang,
        "Cette entrée est réservée à la personne qui l’héberge. Le mot de passe se trouve dans son fichier config/gestion.",
        "This entrance is for the person who hosts it. The password is in its config/gestion file.",
    );
    ui::gate(lang, Gate { title_html: &k("relay.pages.manager.yourRelay"), lead_html: &lead, body: &body, on: true, home: "/", here: "/gestion", head: "" })
}

/// Un refus, sur la même page.
pub fn refused(lang: Lang) -> String {
    let body = ui::link(&format!("/gestion?lang={}", lang.code()), "gr", "", &h(lang, "relay.pages.horsl.tryAgain"));
    ui::gate(
        lang,
        Gate {
            title_html: &t(lang, "Formulaire refusé", "Form refused"),
            lead_html: &t(lang, "Il a expiré, ou il ne vient pas de cette page.", "It has expired, or it doesn’t come from this page."),
            body: &body,
            on: false,
            home: "/gestion",
            here: "/gestion",
            head: "",
        },
    )
}

// --- Les demandes ------------------------------------------------------------------------

/// Un appareil qui attend l'accord du gestionnaire.
#[derive(Debug, Clone, Default)]
pub struct Asking {
    pub code: String,
    pub name: String,
    /// « KyberNow Link · Il y a 4 min ».
    pub detail: String,
}

fn asking(f: &Frame<'_>, list: &[Asking]) -> String {
    if list.is_empty() {
        return format!("<section class=\"r-dem\"><h2>{}</h2><p class=\"d2\">{}</p></section>", f.k("relay.admin.devices.title"), f.k("relay.admin.devices.empty"));
    }
    let rows: String = list
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let of = format!("<span class=\"sr\">\u{202F}: {}</span>", esc(&d.name));
            let buttons = format!(
                "{}{}",
                ui::submit(if i == 0 { "pt pr" } else { "pt" }, "", &format!("{}{of}", f.k("relay.admin.devices.accept")), "accepter"),
                ui::submit("pt nu", "", &format!("{}{of}", f.k("relay.admin.devices.refuse")), "refuser"),
            );
            format!(
                "<li><div><b>{}</b><small>{}</small></div><span class=\"mono\">{}</span><div class=\"act\">{}</div></li>",
                esc(&d.name),
                esc(&d.detail),
                esc(&d.code),
                f.form("/gestion", &[("code", &d.code), ("vers", f.here.path())], &buttons),
            )
        })
        .collect();
    format!("<section class=\"r-dem\"><h2>{}</h2><p class=\"d2\">{}</p><ul>{rows}</ul></section>", f.k("relay.admin.devices.title"), f.k("relay.admin.devices.help"))
}

// --- L'accueil : la carte du relais ----------------------------------------------------------

/// Ce que fait un ordinateur, vu du relais.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Live {
    /// Une session passe par le relais.
    Session,
    /// Relié, sans session.
    Linked,
    #[default]
    Off,
}

/// Un ordinateur relié au relais.
#[derive(Debug, Clone, Default)]
pub struct Machine {
    pub id: String,
    pub name: String,
    pub team: String,
    pub live: Live,
    /// L'état en mots, et ce qu'il y a à en dire de plus.
    pub words: String,
    pub detail: String,
    /// Le code à retirer (relais à appareils approuvés).
    pub code: String,
    /// Ce compte peut ouvrir son Admin.
    pub admin: bool,
    /// « Ouvrir dans le navigateur » : ce que ce compte y peut, comme dans son espace.
    pub web: Option<Right>,
    /// « Réveiller » : dessiné pour le banc, jamais rempli par le relais.
    pub later_button: String,
}

impl Machine {
    /// La page de l'espace du compte qui ouvre l'écran : la gestion n'a pas ses formulaires.
    fn screen_href(&self, f: &Frame<'_>) -> String {
        format!("/compte/ecran{}&amp;id={}", f.q(), pct(&self.id))
    }

    fn dot(&self) -> &'static str {
        match self.live {
            Live::Session => "veille",
            Live::Linked => "",
            Live::Off => "eteint",
        }
    }

    fn state(&self) -> String {
        let detail = if self.detail.is_empty() { String::new() } else { format!("<small>{}</small>", esc(&self.detail)) };
        format!("{}<span>{}{detail}</span>", ui::dot(self.dot()), esc(&self.words))
    }

    fn acts(&self, f: &Frame<'_>, short: bool) -> String {
        let of = format!("<span class=\"sr\">\u{202F}: {}</span>", esc(&self.name));
        let mut out = String::new();
        if let Some(right) = self.web {
            out.push_str(&format!("<a class=\"bt web pt\" href=\"{}\" target=\"_blank\" rel=\"noopener\">{}<span>{}{of}</span>{}</a>", self.screen_href(f), ui::pic("navigateur"), web_label(f.lang, right), ui::pic("biais")));
        } else if !self.later_button.is_empty() {
            out.push_str(&format!("<button type=\"button\" class=\"bt pt\"><span>{}{of}</span></button>", esc(&self.later_button)));
        }
        if self.admin && self.live != Live::Off {
            let label = f.k(if short { "admin.features.cpt.adminC" } else { "admin.features.cpt.admin" });
            out.push_str(&format!(
                "<a class=\"bt nu pt\" href=\"/compte/admin{}&amp;id={}\"><span aria-hidden=\"true\">{label}</span><span class=\"sr\">{}</span></a>",
                f.q(),
                pct(&self.id),
                h_with(f.lang, "admin.features.cpt.adminDe", &[("n", &self.name)]),
            ));
        }
        out
    }
}

/// Comment va le relais.
#[derive(Debug, Clone, Default)]
pub enum Health {
    #[default]
    Good,
    /// Un point à voir, en HTML, et la page qui l'explique.
    Watch(String),
    /// Un problème à régler, en HTML.
    Problem(String),
}

#[derive(Debug, Clone, Default)]
pub struct HomeView {
    pub health: Health,
    pub asking: Vec<Asking>,
    pub machines: Vec<Machine>,
    pub sessions: usize,
    /// L'ordinateur dont la fiche est ouverte.
    pub open: String,
    /// En bas : `(page, ce qu'elle dit)`.
    pub foot: Vec<(Tab, String)>,
    /// Le choix « 3 ordinateurs, 40 ordinateurs » des maquettes : dessiné pour le banc seulement.
    pub later_size: Option<usize>,
}

/// Au-delà, le reste est compté sous la carte.
const MAP_MAX: usize = 40;

/// Où se place chaque ordinateur, dans un repère de 620 × 500 : `(taille, x, y)`, le centre en `(310, cy)`.
pub fn places(n: usize) -> (f64, Vec<(f64, f64, f64)>) {
    let at = |deg: f64, rx: f64, ry: f64| (310.0 + deg.to_radians().cos() * rx, 238.0 + deg.to_radians().sin() * ry);
    if n <= 4 {
        let angles: &[f64] = if n > 3 { &[-148.0, -32.0, 32.0, 148.0] } else { &[-148.0, -32.0, 90.0] };
        let list = angles
            .iter()
            .take(n)
            .enumerate()
            .map(|(i, a)| {
                let (x, y) = at(*a, 226.0, if n <= 3 && i == 2 { 178.0 } else if n > 3 && i > 1 { 190.0 } else { 150.0 });
                (96.0, x, y)
            })
            .collect();
        return (238.0, list);
    }
    // Deux anneaux : quatorze ordinateurs, puis vingt-six.
    let list = (0..n.min(MAP_MAX))
        .map(|i| {
            let outer = i >= 14;
            let (k, m) = if outer { (i - 14, 26) } else { (i, 14) };
            let a = (k as f64 / m as f64 + if outer { 0.019 } else { 0.0 }) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            let (rx, ry) = if outer { (278.0, 220.0) } else { (172.0, 134.0) };
            (if outer { 40.0 } else { 44.0 }, 310.0 + a.cos() * rx, 242.0 + a.sin() * ry)
        })
        .collect();
    (242.0, list)
}

fn map(f: &Frame<'_>, v: &HomeView) -> String {
    let (cy, places) = places(v.machines.len());
    let few = v.machines.len() <= 4;
    let shown: Vec<(&Machine, (f64, f64, f64))> = v.machines.iter().zip(places).collect();
    let lines: String = shown
        .iter()
        .map(|(m, (_, x, y))| {
            let class = match m.live {
                Live::Session => "vif",
                Live::Linked => "",
                Live::Off => "hors",
            };
            format!("<path class=\"{class}\" d=\"M310 {cy}L{x:.1} {y:.1}\"/>")
        })
        .collect();
    let core = if few { 138.0 } else { 112.0 };
    let nodes: String = shown
        .iter()
        .map(|(m, (size, x, y))| {
            let open = !v.open.is_empty() && m.id == v.open;
            let href = if open { f.href(Tab::Home) } else { format!("{}&amp;fiche={}", f.href(Tab::Home), pct(&m.id)) };
            // Le nom tient sous le bloc ; sans lui, l'infobulle et le nom lu suffisent.
            let (left, width, name) = if few { (x - 100.0, 200.0, format!("<b>{}</b>", esc(&m.name))) } else { (x - size / 2.0, *size, String::new()) };
            format!(
                "<foreignObject x=\"{left:.1}\" y=\"{:.1}\" width=\"{width}\" height=\"{}\"><a xmlns=\"http://www.w3.org/1999/xhtml\" class=\"r-nd t{size}{}\" href=\"{href}\" title=\"{name_t}\" aria-label=\"{name_t}, {}\"{}>{}{name}</a></foreignObject>",
                y - size / 2.0,
                if few { size + 34.0 } else { *size },
                if open { " la" } else { "" },
                esc(&m.words),
                if open { " aria-current=\"true\"" } else { "" },
                ui::block(m.live != Live::Off),
                name_t = esc(&m.name),
            )
        })
        .collect();
    let busy = shown.iter().filter(|(m, _)| m.live == Live::Session).count();
    let count = count(f, v.machines.len(), "relay.admin.un", "relay.admin.ordinateurs");
    let size = v
        .later_size
        .map(|on| {
            let choices: String = [3usize, 40]
                .iter()
                .enumerate()
                .map(|(i, n)| format!("<a href=\"#\"{}>{}</a>", if i == on { " aria-current=\"true\"" } else { "" }, h_with(f.lang, "relay.admin.ordinateurs", &[("n", &n.to_string())])))
                .collect();
            format!("<nav class=\"choix\" aria-label=\"{}\">{choices}</nav>", f.k("relay.admin.taille"))
        })
        .unwrap_or_default();
    let card = shown.iter().position(|(m, _)| !v.open.is_empty() && m.id == v.open).map(|i| fiche(f, shown[i].0, if few { format!("f{}{i}", v.machines.len().max(3)) } else { format!("g{i}") })).unwrap_or_default();
    let more = v.machines.len().saturating_sub(MAP_MAX);
    let more = if more > 0 { format!("<p class=\"r-reste\"><a href=\"{}\">{}</a></p>", f.href(Tab::Devices), h_with(f.lang, "relay.admin.plus", &[("n", &more.to_string())])) } else { String::new() };
    format!(
        "<section class=\"r-res\"><header><h2 class=\"sr\">{}</h2>{size}</header><div class=\"r-cadre\"><svg class=\"r-net n{}\" viewBox=\"0 0 620 500\" role=\"group\" aria-label=\"{count}, {busy} : {}\"><g aria-hidden=\"true\">{lines}<foreignObject x=\"{:.1}\" y=\"{:.1}\" width=\"{core}\" height=\"{core}\"><i xmlns=\"http://www.w3.org/1999/xhtml\" class=\"r-coeur\"></i></foreignObject></g>{nodes}</svg>{card}</div>{more}<ul class=\"r-leg\"><li><i class=\"vif\"></i>{}</li><li><i></i>{}</li><li><i class=\"hors\"></i>{}</li></ul></section>",
        f.k("relay.admin.carte"),
        if few { 0 } else { 1 },
        f.k("relay.admin.passe"),
        310.0 - core / 2.0,
        cy - core / 2.0,
        f.k("relay.admin.passe"),
        f.k("relay.admin.libre"),
        f.k("relay.admin.hors"),
    )
}

/// La fiche d'un ordinateur, à côté de son bloc ; `at` : la classe de sa place (`relais.css`).
fn fiche(f: &Frame<'_>, m: &Machine, at: String) -> String {
    let acts = m.acts(f, false);
    let acts = if acts.is_empty() { String::new() } else { format!("<div class=\"act\">{acts}</div>") };
    let team = if m.team.is_empty() { String::new() } else { format!("<small>{}</small>", esc(&m.team)) };
    format!(
        "<div class=\"r-fi dalle {at}\" id=\"fiche\" role=\"region\" aria-label=\"{name}\"><h3>{name}</h3>{team}<a class=\"o-ic\" href=\"{}\" aria-label=\"{}\">{}</a><p class=\"r-dit\">{}</p>{acts}</div>",
        f.href(Tab::Home),
        f.k("admin.features.cpt.fermer"),
        ui::pic("non"),
        m.state(),
        name = esc(&m.name),
    )
}

fn count(f: &Frame<'_>, n: usize, one: &str, many: &str) -> String {
    if n == 1 { f.k(one) } else { h_with(f.lang, many, &[("n", &n.to_string())]) }
}

pub fn home(f: &Frame<'_>, v: &HomeView) -> String {
    // La carte montre aussi les ordinateurs hors ligne : ils ne sont pas reliés.
    let linked = v.machines.iter().filter(|m| m.live != Live::Off).count();
    let words = match f.lang {
        Lang::Fr => format!(
            "{linked} ordinateur{s} relié{s}, {} session{t} en cours.",
            v.sessions,
            s = if linked > 1 { "s" } else { "" },
            t = if v.sessions > 1 { "s" } else { "" }
        ),
        Lang::En => format!("{linked} computer{} connected, {} session{} in progress.", if linked == 1 { "" } else { "s" }, v.sessions, if v.sessions == 1 { "" } else { "s" }),
    };
    let status = match &v.health {
        Health::Good => format!("<section class=\"r-etat\"><h1>{}</h1><p>{words}</p></section>", f.k("relay.admin.status.good.label")),
        Health::Watch(why) => format!(
            "<section class=\"r-etat\"><h1>{}</h1><p>{why}</p><div class=\"act\">{}</div></section>",
            f.k("relay.admin.status.watch.label"),
            ui::link(&f.href(Tab::Version), "pt", "", &f.tr("Voir quoi faire", "See what to do")),
        ),
        Health::Problem(why) => format!("<section class=\"r-etat\"><h1>{}</h1><p>{why}</p></section>", f.k("relay.admin.status.problem.label")),
    };
    let foot: String = v
        .foot
        .iter()
        .map(|(tab, words)| {
            let label = match tab {
                Tab::Accounts => "relay.admin.accounts.title",
                Tab::Teams => "relay.admin.teams.title",
                Tab::Sso => "relay.admin.nav.sso",
                Tab::Version => "relay.admin.version.title",
                tab => tab.key(),
            };
            format!("<li><a href=\"{}\"><small>{}</small><b>{}</b>{}</a></li>", f.href(*tab), f.k(label), esc(words), ui::pic("suite"))
        })
        .collect();
    let class = match v.health {
        Health::Good => "r-home p-home",
        _ => "r-home p-home avis",
    };
    f.page(&f.k("relay.admin.title"), class, &format!("{status}{}{}<ul class=\"r-bas\">{foot}</ul>", asking(f, &v.asking), map(f, v)))
}

// --- Les appareils -----------------------------------------------------------------------------

/// Une app acceptée ou refusée.
#[derive(Debug, Clone, Default)]
pub struct App {
    pub code: String,
    pub name: String,
    /// « KyberNow Link 0.90 ».
    pub app: String,
    pub on: bool,
    pub seen: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum List {
    #[default]
    Computers,
    Apps,
    Refused,
}

#[derive(Debug, Clone, Default)]
pub struct DevicesView {
    pub asking: Vec<Asking>,
    /// Le relais demande l'accord du gestionnaire pour chaque appareil.
    pub approval: bool,
    pub machines: Vec<Machine>,
    pub apps: Vec<App>,
    pub refused: Vec<App>,
    pub list: List,
    pub search: String,
    /// L'appareil que l'on retire, à confirmer.
    pub removing: String,
}

fn table(f: &Frame<'_>, class: &str, columns: &[String], rows: &str) -> String {
    let columns: String = columns.iter().map(|c| format!("<span role=\"columnheader\">{c}</span>")).collect();
    format!(
        "<div class=\"r-tab {class}\" role=\"table\"><div role=\"rowgroup\"><div role=\"row\" class=\"th\">{columns}<span role=\"columnheader\"><span class=\"sr\">{}</span></span></div></div><div class=\"r-corps\" role=\"rowgroup\">{rows}</div></div>",
        f.tr("Ce que vous pouvez faire", "What you can do")
    )
}

fn cell(html: &str) -> String {
    format!("<span role=\"cell\">{html}</span>")
}

fn trash(href: &str, label: &str) -> String {
    icon_link(href, "corbeille", label)
}

fn icon_link(href: &str, pic: &str, label: &str) -> String {
    format!("<a class=\"o-ic\" href=\"{href}\" title=\"{label}\" aria-label=\"{label}\">{}</a>", ui::pic(pic))
}

pub fn devices(f: &Frame<'_>, v: &DevicesView) -> String {
    let base = f.href(Tab::Devices);
    let list_word = |l: List| match l {
        List::Computers => "",
        List::Apps => "&amp;liste=apps",
        List::Refused => "&amp;liste=refuses",
    };
    let remove = |code: &str, name: &str| {
        if code.is_empty() {
            return String::new();
        }
        let label = format!("{}\u{202F}: {}", f.k("relay.admin.devices.remove"), esc(name));
        trash(&format!("{base}{}&amp;retirer={}", list_word(v.list), pct(code)), &label)
    };
    // Retirer l'oublie, refuser le garde dehors.
    let ask = |code: &str, refused: bool| {
        if code.is_empty() || code != v.removing {
            return String::new();
        }
        let mut buttons = ui::submit("pt", "", &f.k("relay.admin.devices.remove"), "retirer");
        if refused {
            buttons.push_str(&ui::submit("pt", "", &f.k("relay.admin.devices.accept"), "accepter"));
        } else {
            buttons.push_str(&ui::submit("pt", "", &f.k("relay.admin.devices.refuse"), "refuser"));
        }
        format!(
            "<div class=\"r-ask\" role=\"cell\"><p>{}</p>{}{}</div>",
            f.k("relay.admin.devices.removeHelp"),
            f.form("/gestion", &[("code", code), ("vers", Tab::Devices.path())], &buttons),
            ui::link(&format!("{base}{}", list_word(v.list)), "pt nu", "", &f.k("admin.common.cancel")),
        )
    };
    let wanted = v.search.trim().to_lowercase();
    let body = match v.list {
        List::Computers => {
            let rows: String = v
                .machines
                .iter()
                .filter(|m| wanted.is_empty() || format!("{} {}", m.name, m.team).to_lowercase().contains(&wanted))
                .map(|m| {
                    format!(
                        "<div role=\"row\">{}{}<span role=\"cell\" class=\"r-dit\">{}</span>{}{}</div>",
                        cell(&format!("<b>{}</b>", esc(&m.name))),
                        cell(&esc(&m.team)),
                        m.state(),
                        cell(&format!("{}{}", m.acts(f, true), remove(&m.code, &m.name))),
                        ask(&m.code, false),
                    )
                })
                .collect();
            let rows = if rows.is_empty() { format!("<p class=\"r-vide\">{}</p>", if wanted.is_empty() { f.tr("Aucun ordinateur pour l’instant.", "No computers yet.") } else { f.k("admin.features.cpt.rien") }) } else { rows };
            table(f, "c5", &[f.k("relay.admin.col.nom"), f.k("relay.admin.col.equipe"), f.k("relay.admin.col.vu")], &rows)
        }
        list => {
            let refused = list == List::Refused;
            let rows: String = (if refused { &v.refused } else { &v.apps })
                .iter()
                .map(|d| {
                    let state = format!("{}{}", ui::dot(if d.on { "" } else { "eteint" }), esc(&d.seen));
                    format!("<div role=\"row\">{}{}{}{}{}</div>", cell(&format!("<b>{}</b>", esc(&d.name))), cell(&esc(&d.app)), cell(&state), cell(&remove(&d.code, &d.name)), ask(&d.code, refused))
                })
                .collect();
            let rows = if rows.is_empty() { format!("<p class=\"r-vide\">{}</p>", f.tr("Aucune app acceptée.", "No accepted app.")) } else { rows };
            table(f, "c3", &[f.k("relay.admin.col.nom"), f.k("relay.admin.col.app"), f.k("relay.admin.col.vu")], &rows)
        }
    };
    let mut choices = vec![(List::Computers, format!("{} ({})", f.k("relay.space.computers"), v.machines.len()))];
    if v.approval {
        choices.push((List::Apps, format!("Apps ({})", v.apps.len())));
        if !v.refused.is_empty() {
            choices.push((List::Refused, format!("{} ({})", f.tr("Refusés", "Refused"), v.refused.len())));
        }
    }
    let choices: String = choices.into_iter().map(|(l, label)| format!("<a href=\"{base}{}\"{}>{label}</a>", list_word(l), if l == v.list { " aria-current=\"true\"" } else { "" })).collect();
    let search = if v.list == List::Computers {
        format!(
            "<form class=\"champ r-ch2\" role=\"search\" method=\"get\" action=\"{}\"><input type=\"hidden\" name=\"lang\" value=\"{}\"><label class=\"sr\" for=\"r-cherche\">{label}</label><input id=\"r-cherche\" name=\"nom\" type=\"search\" value=\"{}\" placeholder=\"{label}\" autocomplete=\"off\" spellcheck=\"false\"></form>",
            Tab::Devices.path(),
            f.lang.code(),
            esc(&v.search),
            label = f.k("admin.features.cpt.cherche"),
        )
    } else {
        String::new()
    };
    let text = if !v.approval {
        f.tr("Ce relais accepte tous les appareils.", "This relay accepts every device.")
    } else {
        f.k(if v.asking.is_empty() { "relay.admin.devices.empty" } else { "relay.admin.devices.help" })
    };
    let waiting = if v.asking.is_empty() { String::new() } else { asking(f, &v.asking) };
    let page = format!(
        "{}{waiting}<div class=\"r-outils\"><nav class=\"choix\" aria-label=\"{}\">{choices}</nav>{search}</div>{body}",
        f.heading(&f.k("relay.admin.nav.devices"), &text, ""),
        f.tr("Ce que vous voulez voir", "What you want to see"),
    );
    f.page(&f.k("relay.admin.nav.devices"), "r-page p-devices", &page)
}

// --- Les comptes ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct AccountRow {
    pub email: String,
    pub name: String,
    /// « Entreprise (SSO) », « Mot de passe ».
    pub how: String,
    pub teams: String,
    pub seen: String,
    pub suspended: bool,
    /// Une application de codes le protège : elle peut être retirée.
    pub codes: bool,
    /// Son mot de passe a été refait par e-mail, et sa passkey d'avant est attendue pour gérer ses équipes.
    pub awaited: bool,
    /// Le compte de la personne qui gère : il ne se suspend pas lui-même.
    pub mine: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AccountsView {
    pub rows: Vec<AccountRow>,
    /// Le compte que l'on supprime, à confirmer.
    pub deleting: String,
    /// Le compte dont on retire l'application de codes, à confirmer.
    pub uncoding: String,
    /// Le compte dont on dit avoir vérifié la personne, à confirmer.
    pub checking: String,
    /// Ce que deviennent ses familles et équipes, en phrases.
    pub fates: Vec<String>,
    /// Un avis : ses mots, et si c'est une réussite.
    pub notice: Option<(String, bool)>,
}

pub fn accounts(f: &Frame<'_>, v: &AccountsView) -> String {
    let base = f.href(Tab::Accounts);
    let rows: String = v
        .rows
        .iter()
        .map(|a| {
            let shown = if a.name.is_empty() { &a.email } else { &a.name };
            let email = if a.name.is_empty() || a.email.is_empty() { String::new() } else { format!("<small>{}</small>", esc(&a.email)) };
            let state = if a.suspended { format!("{}{}", ui::dot("eteint"), f.k("relay.admin.suspendu")) } else { format!("{}{}", ui::dot(""), esc(&a.seen)) };
            let acts = if a.mine {
                format!("<span class=\"d2\">{}</span>", f.tr("Votre compte", "Your account"))
            } else {
                let (action, key) = if a.suspended { ("reprendre", "relay.admin.accounts.resume") } else { ("suspendre", "relay.admin.accounts.suspend") };
                let of = format!("<span class=\"sr\">\u{202F}: {}</span>", esc(shown));
                let codes = if a.codes {
                    let label = f.tr("Retirer l’application de codes", "Remove the code app");
                    icon_link(&format!("{base}&amp;codes={}", pct(&a.email)), "code", &format!("{label}\u{202F}: {}", esc(shown)))
                } else {
                    String::new()
                };
                // Les deux à la fois : une application de codes ajoutée depuis n'ôte pas l'attente.
                let person = if a.awaited {
                    let label = f.tr("Rendre la gestion de ses équipes", "Give back team management");
                    icon_link(&format!("{base}&amp;verifier={}", pct(&a.email)), "passkey", &format!("{label}\u{202F}: {}", esc(shown)))
                } else {
                    String::new()
                };
                format!(
                    "{}{codes}{person}{}",
                    f.form(Tab::Accounts.path(), &[("email", &a.email)], &ui::submit("pt", "", &format!("{}{of}", f.k(key)), action)),
                    trash(&format!("{base}&amp;supprimer={}", pct(&a.email)), &format!("{}\u{202F}: {}", f.k("relay.admin.accounts.delete"), esc(shown))),
                )
            };
            let ask = if !a.mine && v.deleting == a.email && !v.deleting.is_empty() {
                format!(
                    "<div class=\"r-ask\" role=\"cell\"><p>{}{}</p>{}{}</div>",
                    h_with(f.lang, "relay.admin.accounts.deleteConfirm", &[("personne", shown)]),
                    v.fates.iter().map(|w| format!("<br>{}", esc(w))).collect::<String>(),
                    f.form(Tab::Accounts.path(), &[("email", &a.email)], &ui::submit("pt", "", &f.k("relay.admin.accounts.delete"), "supprimer")),
                    ui::link(&base, "pt nu", "", &f.k("admin.common.cancel")),
                )
            } else if !a.mine && a.awaited && v.checking == a.email {
                let who = esc(shown);
                format!(
                    "<div class=\"r-ask\" role=\"cell\"><p>{}</p>{}{}</div>",
                    f.tr(
                        &format!("Laisser {who} gérer de nouveau ses équipes sans sa passkey d’avant ? Son mot de passe a été refait par e-mail. Vérifiez d’abord, autrement que par e-mail, que c’est bien cette personne. Elle en sera prévenue."),
                        &format!("Let {who} manage their teams again without their earlier passkey? Their password was reset by email. First check, other than by email, that it’s really this person. They will be told."),
                    ),
                    f.form(Tab::Accounts.path(), &[("email", &a.email)], &ui::submit("pt", "", &f.tr("C’est bien cette personne", "It’s really them"), "verifier")),
                    ui::link(&base, "pt nu", "", &f.k("admin.common.cancel")),
                )
            } else if !a.mine && a.codes && v.uncoding == a.email {
                let who = esc(shown);
                format!(
                    "<div class=\"r-ask\" role=\"cell\"><p>{}</p>{}{}</div>",
                    f.tr(
                        &format!("Retirer l’application de codes de {who} et ses codes de secours ? Vérifiez d’abord, autrement que par e-mail, que la demande vient bien de cette personne. Elle en sera prévenue."),
                        &format!("Remove {who}’s code app and recovery codes? First check, other than by email, that this person really asked for it. They will be told."),
                    ),
                    f.form(Tab::Accounts.path(), &[("email", &a.email)], &ui::submit("pt", "", &f.tr("Retirer", "Remove"), "retirer-codes")),
                    ui::link(&base, "pt nu", "", &f.k("admin.common.cancel")),
                )
            } else {
                String::new()
            };
            format!("<div role=\"row\">{}{}{}{}{}{ask}</div>", cell(&format!("<b>{}</b>{email}", esc(shown))), cell(&esc(&a.how)), cell(&esc(&a.teams)), cell(&state), cell(&acts))
        })
        .collect();
    let rows = if rows.is_empty() { format!("<p class=\"r-vide\">{}</p>", f.tr("Aucun compte.", "No account.")) } else { rows };
    let notice = v.notice.as_ref().map(|(words, ok)| format!("<div class=\"w-avis\">{}</div>", notice_line(&esc(words), *ok))).unwrap_or_default();
    let page = format!(
        "{}{notice}{}<p class=\"d2 r-n\">{}</p>",
        f.heading(&f.k("relay.admin.accounts.title"), &f.k("relay.admin.accounts.text"), ""),
        table(f, "c4", &[f.k("relay.admin.col.nom"), f.k("relay.admin.col.acces"), f.k("relay.admin.col.equipe"), f.k("relay.admin.col.vu")], &rows),
        f.k("relay.admin.accounts.suspendHelp"),
    );
    f.page(&f.k("relay.admin.accounts.title"), "r-page p-accounts", &page)
}

// --- Les équipes -----------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct TeamCard {
    pub name: String,
    pub people: Vec<String>,
    pub machines: Vec<Machine>,
}

pub fn teams(f: &Frame<'_>, list: &[TeamCard]) -> String {
    let cards: String = list
        .iter()
        .map(|e| {
            let more = |n: usize| if n > 0 { format!("<li class=\"plus\">{}</li>", h_with(f.lang, "relay.admin.plus", &[("n", &n.to_string())])) } else { String::new() };
            let people: String = e.people.iter().take(6).map(|p| format!("<li>{}{}</li>", ui::initial(p), esc(p))).collect();
            let machines: String = e
                .machines
                .iter()
                .take(2)
                .map(|m| {
                    let web = if let Some(right) = m.web {
                        let label = format!("{}\u{202F}: {}", web_label(f.lang, right), esc(&m.name));
                        format!("<a class=\"o-ic\" href=\"{}\" target=\"_blank\" rel=\"noopener\" title=\"{label}\" aria-label=\"{label}\">{}</a>", m.screen_href(f), ui::pic("navigateur"))
                    } else {
                        String::new()
                    };
                    format!("<li>{}<span><b>{}</b><small>{}</small></span>{web}</li>", ui::block(m.live != Live::Off), esc(&m.name), esc(&m.words))
                })
                .collect();
            format!(
                "<article class=\"dalle\"><h2>{}</h2><p class=\"d2\">{}, {}</p><ul class=\"g\">{people}{}</ul><ul class=\"o\">{machines}{}</ul></article>",
                esc(&e.name),
                count(f, e.people.len(), "relay.admin.une", "relay.admin.personnes"),
                count(f, e.machines.len(), "relay.admin.un", "relay.admin.ordinateurs"),
                more(e.people.len().saturating_sub(6)),
                more(e.machines.len().saturating_sub(2)),
            )
        })
        .collect();
    // Une équipe se crée depuis un compte : son premier propriétaire.
    let create = if f.by_account { ui::link(&format!("/compte/organisations/creer{}&amp;genre=equipe", f.q()), "pr", "plus", &f.k("relay.admin.teams.create")) } else { String::new() };
    let body = if cards.is_empty() {
        format!("<p class=\"r-vide\">{}</p>", f.tr("Aucune équipe pour l’instant. Elles se créent depuis un compte.", "No teams yet. They are created from an account."))
    } else {
        format!("<div class=\"r-eq\">{cards}</div>")
    };
    f.page(&f.k("relay.admin.teams.title"), "r-page p-teams", &format!("{}{body}", f.heading(&f.k("relay.admin.teams.title"), &f.k("relay.admin.teams.text"), &create)))
}

// --- Le SSO ----------------------------------------------------------------------------------------

/// Un essai de la connexion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trial {
    #[default]
    None,
    /// Dessiné pour le banc : la personne est alors chez le fournisseur.
    Running,
    Passed,
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct SsoView {
    /// Le fournisseur, son numéro ; aucun : pas encore reliée.
    pub providers: Vec<String>,
    pub callback: String,
    /// Qui se connecte encore par mot de passe, en mots.
    pub password: String,
    pub trial: Trial,
    /// Le dernier essai, en mots.
    pub last: String,
}

pub fn sso(f: &Frame<'_>, v: &SsoView) -> String {
    let done = |dot: &str, words: String| format!("<span class=\"o-etat\" role=\"status\">{}{words}</span>", ui::dot(dot));
    let act = match v.trial {
        Trial::Running => done("veille", f.k("relay.admin.sso.essai")),
        Trial::Passed => done("", f.k("relay.admin.sso.reussi")),
        _ if v.providers.is_empty() => String::new(),
        trial => format!(
            "{}{}",
            if trial == Trial::Failed { done("alerte", f.tr("L’essai n’a pas abouti", "The test didn’t go through")) } else { String::new() },
            match v.providers.as_slice() {
                // Chaque fournisseur s'essaie.
                [_, _, ..] => v
                    .providers
                    .iter()
                    .enumerate()
                    .map(|(n, name)| ui::link(&format!("/gestion/sso/essai{}&amp;p={n}", f.q()), if n == 0 { "pr" } else { "" }, "", &f.tr(&format!("Essayer {}", esc(name)), &format!("Test {}", esc(name)))))
                    .collect::<String>(),
                _ => ui::link(&format!("/gestion/sso/essai{}", f.q()), "pr", "", &f.k("relay.admin.sso.test")),
            },
        ),
    };
    let steps: String = [ui::logo_symbol(), ui::pic("teams"), ui::block(true).to_string()]
        .iter()
        .enumerate()
        .map(|(i, icon)| format!("<li><i aria-hidden=\"true\">{icon}</i><p>{}</p></li>", f.k(["relay.admin.sso.etapes.0", "relay.admin.sso.etapes.1", "relay.admin.sso.etapes.2"][i])))
        .collect();
    let class = match v.trial {
        Trial::Running => "r-ch cours",
        Trial::Passed => "r-ch fait",
        _ => "r-ch",
    };
    let line = |label: String, value: String| format!("<div><dt>{label}</dt><dd>{value}</dd></div>");
    let provider = if v.providers.is_empty() {
        format!("{}<b>{}</b>", ui::dot("eteint"), f.k("relay.admin.sso.off"))
    } else {
        format!("{}<b>{}</b>", ui::dot(""), h_with(f.lang, "relay.admin.sso.on", &[("equipe", &v.providers.join(", "))]))
    };
    let mut lines = line(f.k("relay.admin.sso.fournisseur"), provider);
    lines.push_str(&line(f.k("relay.admin.sso.adresse"), format!("<span class=\"mono\">{}</span>", esc(&v.callback))));
    lines.push_str(&line(f.k("relay.admin.sso.regle"), esc(&v.password)));
    if !v.last.is_empty() {
        lines.push_str(&line(f.k("relay.admin.sso.dernier"), esc(&v.last)));
    }
    let page = format!(
        "{}<ol class=\"{class}\">{steps}</ol><dl class=\"r-dl\">{lines}</dl><p class=\"d2 r-n\">{}</p>",
        f.heading(&f.k("relay.admin.sso.title"), &f.k("relay.admin.sso.text"), &act),
        f.k("relay.admin.sso.help"),
    );
    f.page(&f.k("relay.admin.sso.title"), "r-page p-sso", &page)
}

// --- La version --------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct VersionView {
    pub version: String,
    /// Sous le titre, après la pastille.
    pub state: String,
    pub notes: Vec<String>,
    /// Ce qui tourne : le nom, la pastille, la valeur.
    pub running: Vec<(String, &'static str, String)>,
    /// Une commande à taper (fichier `docker-compose.yml` trop ancien).
    pub command: Option<String>,
}

/// Où l'on apprend à mettre à jour un relais.
const UPDATE_GUIDE: &str = "https://github.com/MonsieurNours/kybernow/blob/main/server/relay/README";

pub fn version(f: &Frame<'_>, v: &VersionView) -> String {
    let guide = match f.lang {
        Lang::Fr => format!("{UPDATE_GUIDE}.md#mettre-à-jour"),
        Lang::En => format!("{UPDATE_GUIDE}.en.md#updating"),
    };
    let notes: String = v.notes.iter().map(|n| format!("<li>{}</li>", esc(n))).collect();
    let lines: String = v.running.iter().map(|(name, dot, value)| format!("<div><dt>{}</dt><dd>{}{}</dd></div>", esc(name), ui::dot(dot), esc(value))).collect();
    let command = v
        .command
        .as_ref()
        .map(|c| format!("<section class=\"r-cde\"><p>{}</p><p>{}</p><pre class=\"w-code\" tabindex=\"0\">{}</pre></section>", f.k("relay.admin.status.watch.text"), f.tr("À taper une fois, depuis le dossier du relais :", "To type once, from the relay’s folder:"), esc(c)))
        .unwrap_or_default();
    let title = h_with(f.lang, "relay.admin.version.current", &[("version", &v.version)]);
    let page = format!(
        "<header class=\"a-tit\"><div><h1>{title}</h1><p class=\"d2\">{} {}</p></div><div>{}</div></header>{command}<div class=\"r-ver\"><section><h2>{}</h2><ul>{notes}</ul></section><section><h2>{}</h2><dl class=\"r-dl\">{lines}</dl></section></div>",
        ui::dot(if v.command.is_some() { "alerte" } else { "" }),
        esc(&v.state),
        ui::link(&guide, "", "", &f.k("relay.admin.version.action")),
        f.k("relay.admin.version.nouveau"),
        f.k("relay.admin.version.etat"),
    );
    f.page(&f.k("relay.admin.version.title"), "r-page p-version", &page)
}
