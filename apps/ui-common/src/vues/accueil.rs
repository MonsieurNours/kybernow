//! L'accueil : l'ordinateur choisi, ses titres, les autres ordinateurs ; au bureau et à la télé. Puis ce qui s'ouvre
//! par-dessus : menus, « Tout voir », la recherche, une demande reçue.

use super::dispo::{Fonction, has};
use super::{window_bar, Place, Tint, bt, choix, named, petit, picto, repere, voyant, when};
use crate::cristal::Html;
use crate::html;
use crate::i18n::core_text;
use crate::textes::{list, tx, txv};
use kybernow_rules::titles::plain;

#[derive(Clone, Debug, PartialEq, Default)]
pub enum State {
    #[default]
    Online,
    Offline,
    Searching,
    /// Joignable par le relais.
    Away,
    /// Le réveil est demandé ; par quel ordinateur, s'il y en a un.
    Waking(Option<String>),
    /// Le réveil est resté sans réponse.
    Silent(Option<String>),
    /// Prêté : la phrase entière.
    Lent(String),
    /// Ce qui ne va pas, en une phrase.
    Trouble(String),
    /// Il répond, et son état se dit autrement : « Disponible », « Sur le réseau ».
    Known(String),
    /// Il travaille : « Mise à jour de la Station… ».
    Working(String),
}

impl State {
    /// L'ordinateur ne répond pas : son bloc est éteint.
    pub fn dark(&self) -> bool {
        matches!(self, State::Offline | State::Waking(_) | State::Silent(_))
    }
    pub(super) fn dot(&self) -> &'static str {
        match self {
            State::Offline | State::Searching => "eteint",
            State::Waking(_) | State::Working(_) => "veille",
            State::Silent(_) | State::Lent(_) | State::Trouble(_) => "alerte",
            _ => "",
        }
    }
    pub fn text(&self) -> String {
        match self {
            State::Online => tx("link.home.states.online").into(),
            State::Offline => tx("link.home.states.offline").into(),
            State::Searching => tx("link.home.states.searching").into(),
            State::Away => tx("link.home.states.away").into(),
            State::Waking(_) => tx("link.titles.wake.etat").into(),
            State::Silent(_) => tx("link.titles.wake.rien").into(),
            State::Lent(t) | State::Trouble(t) | State::Known(t) | State::Working(t) => t.clone(),
        }
    }
}

/// Une commande que les maquettes ne montrent pas dans cet état : « Afficher la session », « Demander à Sam »…
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Command {
    /// Ce que l'app reçoit ([`crate::appli::Order::Command`]), ou une commande de l'accueil (`connecter`, `reglages`).
    pub act: &'static str,
    pub label: String,
    pub icon: &'static str,
    pub main: bool,
    /// Elle ne répond pas pour l'instant.
    pub off: bool,
}

/// Un mot sous les profils : mise à jour de la Station, compte.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Banner {
    /// `dispo`, `inst` (par l'installateur), `loin` (pas d'ici), `cours`, `fait`, `echec`, `apres` (le compte).
    pub kind: &'static str,
    pub title: String,
    pub text: String,
    pub acts: Vec<Command>,
}

/// À qui est l'ordinateur montré.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Host,
    /// Il m'est prêté.
    Friend,
    /// On me le partage.
    Guest,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub os: String,
    /// « Écran de 2560 × 1440 à 120 Hz, à la taille de cet écran », ou le texte d'un prêt.
    pub display: String,
    pub tint: Tint,
    pub state: State,
    /// L'image de sa vignette.
    pub picture: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Title {
    pub id: String,
    pub name: String,
    pub source: String,
    pub app: bool,
    pub favourite: bool,
    pub cover: Option<String>,
    /// À la place d'une jaquette absente.
    pub initials: String,
    pub tone: u8,
    pub when: String,
}

#[derive(Clone, Debug, Default)]
pub enum Shelf {
    /// Rien à montrer : le bloc prend la place.
    #[default]
    Hidden,
    Reading,
    Empty,
    Ready { resume: Option<(Title, Option<String>)>, titles: Vec<Title> },
}

#[derive(Clone, Debug, Default)]
pub struct Home {
    pub computer: Computer,
    pub role: Role,
    /// Les titres se regardent seulement, et la phrase qui le dit.
    pub looks: Option<String>,
    /// À la place du nom, et la phrase dessous : l'ordinateur revient d'un prêt.
    pub said: Option<(String, String)>,
    /// Prêté : la rangée reste, ternie, sans « Tout voir ».
    pub lent: bool,
    /// Jeu, Bureau, Max, Auto ; `None` : personnalisé.
    pub profile: Option<usize>,
    pub shelf: Shelf,
    /// Que des apps : « Apps », sinon « Jeux et apps ».
    pub only_apps: bool,
    /// Le titre qui s'ouvrira au réveil.
    pub planned: Option<String>,
    pub lists: Vec<String>,
    pub list: usize,
    /// Les autres ordinateurs, avec leur numéro dans la liste.
    pub others: Vec<(usize, Computer)>,
    /// Une console PlayStation, à la suite des ordinateurs (télé).
    pub console: Option<(String, String, Option<String>)>,
    /// Le nom du compte, ou « Connecter un compte ».
    pub account: String,
    pub menu: Option<Menu>,
    /// Le raccourci de la recherche.
    pub keys: String,
    /// Télé : l'élément choisi, et le texte à côté du titre de la rangée.
    pub focus: String,
    pub shift: f32,
    /// De combien la rangée des autres ordinateurs a avancé ; et ces rangées suivent-elles un doigt : sans délai, alors.
    pub aside: f32,
    pub dragged: bool,
    pub legend: String,
    /// Télé : la rangée des autres ordinateurs est remontée.
    pub low: bool,
    /// L'accueil vient d'arriver : l'ordinateur entre ligne après ligne.
    pub fresh: bool,
    /// À la place des deux boutons, et des profils.
    pub commands: Vec<Command>,
    /// Avec ces commandes, les profils restent.
    pub keeps_profiles: bool,
    /// Une version de l'app est prête : l'en-tête le dit.
    pub update: Option<String>,
    /// « Retrouvez vos ordinateurs partout », en bas (bureau).
    pub card: bool,
    /// La variante de l'accueil dessinée avec les bandeaux et les avis : sans recherche, sans étoiles. Pour la vitrine.
    pub plain: bool,
    /// KyberNow Link OS : l'appareil entier se règle d'ici.
    pub os: bool,
    /// Ce qui ne va pas et que l'on peut régler, sous le nom.
    pub problem: Option<String>,
    pub banner: Option<Banner>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Account,
    Add,
}

/// La jaquette d'un titre. Sans image : ses initiales, sur une des huit teintes de la charte.
pub fn cover(t: &Title) -> Html {
    html!(
        "<span class=\"jq {}\">{}</span>",
        if t.app { "app" } else { "" },
        match &t.cover {
            Some(c) => html!("<img src=\"{}\"></img>", c),
            None => html!("<span class=\"jq-i t{}\">{}</span>", t.tone % 8, t.initials),
        }
    )
}

/// La vignette d'un ordinateur : sa dernière image, son bloc posé dans le coin.
pub fn thumb(c: &Computer) -> Html {
    let off = c.state.dark();
    html!("<span class=\"vg {} {}\">{}{}</span>", if off { "off" } else { "" }, if c.picture.is_none() { "nu" } else { "" }, c.picture.as_ref().map(|p| html!("<img src=\"{}\"></img>", p)), petit(c.tint, !off))
}

fn state_line(s: &State) -> String {
    match s {
        State::Waking(_) => tx("link.home.states.waking").into(),
        s => s.text(),
    }
}

/// Ce que l'on dit d'un réveil demandé, ou resté sans réponse.
fn wake(h: &Home) -> Option<Html> {
    let n = h.computer.name.as_str();
    Some(match &h.computer.state {
        State::Waking(by) => {
            let who = by.as_ref().map_or_else(|| tx("link.titles.wake.moi").to_string(), |p| txv("link.titles.wake.par", &[("p", p)]));
            let then = h.planned.as_ref().map_or_else(|| tx("link.titles.wake.attente").to_string(), |t| txv("link.titles.prevu", &[("t", t), ("n", n)]));
            html!("<div class=\"rv\" role=\"status\"><p><b>{}</b></p><p class=\"d2\">{}</p></div>", who, then)
        }
        State::Silent(by) => {
            let p = by.as_deref().unwrap_or("KyberNow");
            let check: Vec<Html> = list("link.titles.wake.verif").into_iter().take(if by.is_some() { 3 } else { 2 }).map(|x| html!("<li>{}</li>", crate::textes::fill(x, &[("p", p)]))).collect();
            html!("<div class=\"rv\" role=\"status\"><p>{}</p><ul>{}</ul></div>", txv("link.titles.wake.rienT", &[("p", p), ("n", n)]), check)
        }
        _ => return None,
    })
}

const PROFILES: [&str; 4] = ["game", "desktop", "max", "auto"];

pub fn profile_name(i: Option<usize>) -> &'static str {
    tx(&format!("link.home.profiles.{}.name", i.and_then(|i| PROFILES.get(i)).unwrap_or(&"custom")))
}
fn profile_text(i: Option<usize>) -> &'static str {
    tx(&format!("link.home.profiles.{}.text", i.and_then(|i| PROFILES.get(i)).unwrap_or(&"custom")))
}

fn heading(h: &Home) -> &'static str {
    tx(if h.only_apps { "link.titles.apps" } else { "link.titles.mixte" })
}

/// Un bandeau, au bureau ou à la télé.
fn banner(b: &Banner, tv: bool, focus: &str) -> Html {
    let icon = match b.kind { "dispo" | "inst" | "loin" => html!("<i class=\"q-fl\"></i>"), "cours" => picto("update"), "fait" => picto("ok"), "echec" => picto("non"), _ => picto("accounts") };
    let acts: Vec<Html> = b.acts.iter().map(|c| if tv { item_text(c.act, &c.label, if c.main { "ac" } else { "ac nu" }, focus) } else { bt(&c.label, c.act, if c.main { "pt" } else { "nu pt" }, "") }).collect();
    html!("<section class=\"q-ban {}\" role=\"status\">{}<div><b>{}</b>{}</div>{}</section>", b.kind, icon, b.title, when(!b.text.is_empty(), || html!("<small>{}</small>", b.text)), acts)
}

fn problem(h: &Home, tv: bool) -> Option<Html> {
    let p = h.problem.as_ref()?;
    Some(if tv { item_text("probleme", p, "pb", &h.focus) } else { html!("<button class=\"l-pb\" data-a=\"probleme\">{}</button>", p) })
}

// MARK: Bureau

fn desk_titles(h: &Home) -> Option<Html> {
    let n = h.computer.name.as_str();
    let name = heading(h);
    Some(match &h.shelf {
        Shelf::Hidden => return None,
        Shelf::Empty => html!(
            "<section class=\"l-ti\"><div class=\"l-vide\"><span class=\"fant\"><i></i><i></i><i></i></span><div><h2>{}</h2><p class=\"d2\">{}</p>{}</div></div></section>",
            tx("link.titles.vide.0"),
            named("link.titles.vide.1", n),
            bt(tx("link.titles.vide.2"), "choisirapps", "", "apps")
        ),
        Shelf::Reading => html!(
            "<section class=\"l-ti\"><div class=\"l-tt\"><h2>{}</h2><p class=\"d2\" role=\"status\">{}</p></div><div class=\"l-tr lit\"><i class=\"rep\"></i><i></i><i></i><i></i><i></i><i></i><i></i></div></section>",
            name,
            named("link.titles.lecture", n)
        ),
        Shelf::Ready { resume, titles } => {
            let off = h.computer.state.dark();
            let say = if let Some(l) = &h.looks {
                l.clone()
            } else if h.role != Role::Host || !off {
                String::new()
            } else {
                h.planned.as_ref().map_or_else(|| tx("link.titles.eteint").to_string(), |t| txv("link.titles.prevu", &[("t", t), ("n", n)]))
            };
            let first = resume.as_ref().map(|(t, big)| {
                html!(
                    "<div class=\"tu rep\"><button class=\"ti\" data-a=\"titre\" data-v=\"{}\">{}<span class=\"jq-s\">{}</span><span class=\"ti-r\"><small>{}</small><b>{}</b><small>{}</small></span></button></div>",
                    t.id,
                    big.as_ref().map(|b| html!("<img src=\"{}\"></img>", b)),
                    cover(t),
                    tx("link.titles.reprendre"),
                    t.name,
                    t.when
                )
            });
            let rest: Vec<Html> = titles.iter().take(if resume.is_some() { 6 } else { 8 }).map(|t| {
                // Une image et son nom : ni bouton, ni étoile.
                if h.looks.is_some() { return html!("<div class=\"tu\"><span class=\"ti {}\" role=\"img\" aria-label=\"{}\">{}<span class=\"ti-l\"><b>{}</b></span></span></div>", if t.app { "app" } else { "" }, t.name, cover(t), t.name) }
                html!(
                    "<div class=\"tu\"><button class=\"ti {}\" data-a=\"titre\" data-v=\"{}\" aria-label=\"{}\">{}<span class=\"ti-l\"><b>{}</b></span></button>{}</div>",
                    if t.app { "app" } else { "" },
                    t.id,
                    t.name,
                    cover(t),
                    t.name,
                    when(t.favourite, || html!("<span class=\"fv-m\">{}</span>", picto("etoile")))
                )
            }).collect();
            html!(
                "<section class=\"l-ti {}\"><div class=\"l-tt\"><h2>{}</h2><p class=\"d2\">{}</p>{}</div><div class=\"l-tr {}\">{}{}</div></section>",
                if off || h.lent { "off" } else { "" },
                name,
                say,
                when(h.role == Role::Host && !h.lent, || html!("<button class=\"bt nu pt\" data-a=\"tout\"><span>{}</span>{}</button>", tx("link.titles.tout"), when(!h.plain, || picto("suite")))),
                if resume.is_some() { "" } else { "sans-rep" },
                first,
                rest
            )
        }
    })
}

/// L'accueil d'un ordinateur de bureau.
/// En ligne ou non, et son système. Sans ordinateur, il n'y a rien à en dire.
fn state_row(h: &Home, class: &str) -> Option<Html> {
    let c = &h.computer;
    when(!c.id.is_empty(), || html!("<p class=\"{}\">{}<b>{}</b><span class=\"d2\">{}</span></p>", class, voyant(c.state.dot()), if h.said.is_some() { c.name.clone() } else if h.role == Role::Host { c.state.text() } else { c.display.clone() }, c.os))
}

pub fn desk(h: &Home) -> Html {
    let c = &h.computer;
    // Aucun ordinateur : la page propose d'en ajouter un.
    let nobody = c.id.is_empty();
    let off = c.state.dark();
    let said = wake(h);
    let (waiting, silent) = (matches!(c.state, State::Waking(_)), matches!(c.state, State::Silent(_)));
    let main = if nobody {
        bt(tx("link.start.emptyHome.addAComputer"), "ajouter", "pr gr", "plus")
    } else if off {
        if waiting { bt(tx("link.titles.wake.stop"), "arretereveil", "gr", "") } else { bt(tx(if silent { "link.titles.wake.encore" } else { "link.titles.reveiller" }), "reveiller", "pr gr", "power") }
    } else if matches!(c.state, State::Lent(_)) {
        bt(tx("link.home.takeBack"), "reprendre", "pr gr", "")
    } else {
        bt(tx("link.home.connect"), "connecter", "pr gr", "")
    };
    let second = match h.role {
        _ if nobody => bt(tx("link.start.emptyHome.joinWithACode"), "rejoindre", "gr", "code"),
        Role::Friend => bt(tx("link.titles.rendre"), "rendre", "gr", ""),
        Role::Guest => bt(tx("link.titles.quitter"), "rendre", "gr", ""),
        Role::Host if silent => bt(tx("link.titles.wake.regler"), "veille", "gr", ""),
        Role::Host => bt(tx("link.home.computer"), "reglages", "gr", ""),
    };
    let (main, second) = if h.commands.is_empty() { (main, second) } else {
        (html!("{}", h.commands.iter().map(|c| super::bt_off(&c.label, c.act, if c.main { "pr gr" } else { "gr" }, c.icon, c.off)).collect::<Vec<_>>()), Html::default())
    };
    let names: Vec<&str> = (0..4).map(|i| profile_name(Some(i))).collect();
    let profile = when(said.is_none() && !nobody && (h.commands.is_empty() || h.keeps_profiles), || {
        html!("<div class=\"l-prof\">{}<p class=\"d2\">{}</p></div>", choix(tx("link.home.profileLabel"), &names, h.profile, "profil", "haut"), profile_text(h.profile))
    });
    let shown = h.others.iter().take(2).map(|(_, x)| {
        html!("<button data-a=\"pc\" data-v=\"{}\">{}<span><b>{}</b><small>{}{}</small></span></button>", x.id, thumb(x), x.name, voyant(x.state.dot()), state_line(&x.state))
    }).collect::<Vec<_>>();
    let lists: Vec<&str> = h.lists.iter().map(String::as_str).collect();
    html!(
        "<div class=\"l-ui {} {}\" data-mode=\"accueil\">{}<div class=\"l-col {}\">{}<h1>{}</h1>{}<div class=\"l-act\">{}{}</div>{}{}</div>{}<div class=\"l-bas\">{}<div class=\"l-autres\">{}</div>{}{}</div><div class=\"l-haut\">{}{}{}<button class=\"bt nu\" data-a=\"menu\" aria-expanded=\"{}\">{}<span>{}</span></button></div></div>",
        match (&h.shelf, h.plain) { (Shelf::Hidden, _) => "sans-ti", (_, true) => "m-ordi", _ => "" },
        if h.said.is_some() { "dit" } else { "" },
        window_bar(),
        if h.fresh { "neuf" } else { "" },
        state_row(h, "l-etat"),
        if nobody { tx("link.start.emptyHome.findYourComputers") } else { h.said.as_ref().map_or(&c.name, |x| &x.0) },
        match said { Some(s) => s, None if h.said.is_some() => html!("<p class=\"d2\">{}</p>", h.said.as_ref().map_or("", |x| &x.1)), None if nobody => html!("<p class=\"d2\">{}</p>", tx("link.start.emptyHome.withAKybernowAccountYour")), None if h.problem.is_some() => html!("{}", problem(h, false)), None if h.role == Role::Host => html!("<p class=\"d2\">{}</p>", c.display), None => html!("<p class=\"d2\">{}</p>", h.legend) },
        main,
        second,
        profile,
        h.banner.as_ref().map(|b| banner(b, false, "")),
        desk_titles(h),
        when(h.lists.len() > 1 && has(Fonction::Listes), || choix(&core_text("computer_lists.label", &[]), &lists, Some(h.list), "liste", "")),
        shown,
        when(h.card, || html!("<section class=\"q-carte\"><button class=\"q-cc\" data-a=\"autrecompte\">{}<span><b>{}</b><small>{}</small></span></button><button class=\"q-x\" data-a=\"sanscarte\" aria-label=\"{}\">{}</button></section>", picto("accounts"), tx("link.start.accountHint.findYourComputersEverywhere"), tx("link.start.accountHint.onAllYourDevicesEven"), tx("link.start.common.close"), picto("non"))),
        html!("<button class=\"bt nu l-plus\" data-a=\"plus\" aria-expanded=\"{}\">{}<span>{}</span></button>", h.menu == Some(Menu::Add), picto("plus"), tx("link.titles.plus")),
        h.update.as_ref().map(|v| bt(&txv("link.start.update.versionAvailable", &[("v", v)]), "appmaj", "nu q-neuf", "update")),
        when(!h.plain, || html!("<button class=\"bt nu l-rech\" data-a=\"palette\">{}<span>{}</span><kbd>{}</kbd></button>", picto("loupe"), tx("link.titles.search.ouvrir"), h.keys)),
        bt(tx("link.home.settings"), "reglagesapp", "nu", "reglages"),
        h.menu == Some(Menu::Account),
        picto("accounts"),
        h.account
    )
}

// MARK: Télé et console portable

/// Un élément que la télécommande choisit. `vu` : il l'est.
pub fn item(id: &str, inner: Html, class: &str, focus: &str) -> Html {
    html!("<button class=\"t-it {} {}\" data-id=\"{}\" data-a=\"ok\" data-v=\"{}\">{}</button>", class, if id == focus { "vu" } else { "" }, id, id, inner)
}
pub fn item_text(id: &str, text: &str, class: &str, focus: &str) -> Html {
    item(id, html!("{}", text), class, focus)
}

fn tv_titles(h: &Home) -> Option<Html> {
    let n = h.computer.name.as_str();
    let f = h.focus.as_str();
    Some(match &h.shelf {
        Shelf::Hidden => return None,
        Shelf::Empty => html!("<section class=\"t-ti\"><h2>{}</h2><p class=\"d2 t-vide\">{}</p>{}</section>", tx("link.titles.vide.0"), named("link.titles.vide.1", n), item_text("choisirapps", tx("link.titles.vide.2"), "", f)),
        Shelf::Reading => html!("<section class=\"t-ti\"><h2>{}<span class=\"t-leg\">{}</span></h2><div class=\"t-tr lit\"><i class=\"rep\"></i><i></i><i></i><i></i><i></i><i></i><i></i><i></i></div></section>", heading(h), named("link.titles.lecture", n)),
        Shelf::Ready { resume, titles } => {
            let off = h.computer.state.dark();
            // Le titre choisi se nomme ; aucun, la phrase dit pourquoi ils sont là.
            let say = if let Some(l) = h.looks.as_ref().filter(|_| h.legend.is_empty()) {
                l.clone()
            } else if h.looks.is_none() && off && !matches!(h.computer.state, State::Silent(_)) {
                h.planned.as_ref().map_or_else(|| tx("link.titles.eteint").to_string(), |t| txv("link.titles.prevu", &[("t", t), ("n", n)]))
            } else {
                h.legend.clone()
            };
            let first = resume.as_ref().map(|(t, big)| {
                let inner = html!("{}<span class=\"jq-s\">{}</span><span class=\"ti-r\"><small>{}</small><b>{}</b><small>{}</small></span>", big.as_ref().map(|b| html!("<img src=\"{}\"></img>", b)), cover(t), tx("link.titles.reprendre"), t.name, t.when);
                item(&format!("ti-{}", t.id), inner, "tt rep", f)
            });
            let rest: Vec<Html> = titles.iter().take(8).map(|t| tile(&Title { favourite: t.favourite && h.looks.is_none(), ..t.clone() }, "tt", None, f)).collect();
            html!(
                "<section class=\"t-ti {}\"><h2>{}<span class=\"t-leg\" role=\"status\">{}</span></h2><div class=\"t-tr\"><div class=\"t-gl\" style=\"translate:-{}px 0px{}\">{}{}{}</div></div></section>",
                if off || h.lent { "off" } else { "" },
                heading(h),
                say,
                h.shift,
                if h.dragged { ";transition:none" } else { "" },
                first,
                rest,
                when(h.role == Role::Host && !h.plain && !h.lent, || item("tout", html!("<span>{}{}</span>", picto("apps"), tx("link.titles.tout")), "tt fin", f))
            )
        }
    })
}

fn tile(t: &Title, class: &str, name: Option<&str>, focus: &str) -> Html {
    let inner = html!("{}{}{}", cover(t), when(t.favourite, || html!("<i class=\"fv-t\">{}</i>", picto("etoile"))), name.map(|n| html!("<b class=\"tg-n\">{}</b>", n)));
    item(&format!("ti-{}", t.id), inner, &format!("{class}{}", if t.app { " app" } else { "" }), focus)
}

/// Les petites commandes en haut à droite de la télé.
fn tv_top(f: &str, h: &Home) -> Html {
    let one = |id: &str, icon: &str, text: &str| item(id, html!("{}{}", picto(icon), text), "ac", f);
    html!(
        "<div class=\"t-haut\">{}{}{}{}{}{}</div>",
        one("add", "plus", tx("link.tv.home.add")),
        when(!h.plain, || one("join", "code", tx("link.tv.home.join"))),
        h.update.as_ref().map(|v| item("appmaj", html!("{}{}", picto("update"), txv("link.start.update.versionAvailable", &[("v", v)])), "ac", f)),
        when(has(Fonction::EcranEnPlus) && !h.plain, || one("ecran", "ecranplus", tx("link.titles.useAsDisplay.court"))),
        one("settings", "reglages", tx(if h.os { "linkos.legend.boxSettings" } else if h.plain { "link.home.settings" } else { "link.tv.home.settings" })),
        when(h.plain, || one("compte", "accounts", if h.account.is_empty() { tx("link.home.connectAccount") } else { &h.account }))
    )
}

/// L'accueil d'une télé. `hints` : la légende des touches, propre à l'appareil.
pub fn tv(h: &Home, hints: Html) -> Html {
    let c = &h.computer;
    let nobody = c.id.is_empty();
    let f = h.focus.as_str();
    let off = c.state.dark();
    let said = wake(h);
    let (waiting, silent) = (matches!(c.state, State::Waking(_)), matches!(c.state, State::Silent(_)));
    let main = if nobody {
        item_text("connect", tx("link.start.emptyHome.addAComputer"), "pr", f)
    } else if off {
        if waiting { item_text("stop", tx("link.titles.wake.stop"), "", f) } else { item("connect", html!("{}{}", picto("power"), tx(if silent { "link.titles.wake.encore" } else { "link.titles.reveiller" })), "pr", f) }
    } else if matches!(c.state, State::Lent(_)) {
        item_text("connect", tx("link.home.takeBack"), "pr", f)
    } else {
        item_text("connect", tx("link.tv.home.connect"), "pr", f)
    };
    let second = match h.role {
        _ if nobody => item_text("join", tx("link.start.emptyHome.joinWithACode"), "", f),
        Role::Friend => item_text("rendre", tx("link.titles.rendre"), "", f),
        Role::Guest => item_text("rendre", tx("link.titles.quitter"), "", f),
        Role::Host => item_text("computer", tx(if silent { "link.titles.wake.regler" } else { "link.tv.home.computer" }), "", f),
    };
    let (main, second) = if h.commands.is_empty() { (main, second) } else {
        // Le bouton principal porte toujours le même nom : c'est là que le foyer revient.
        (html!("{}", h.commands.iter().map(|c| item(if c.main { "connect" } else { c.act }, html!("{}{}", when(!c.icon.is_empty(), || picto(c.icon)), c.label), match (c.main, c.off) { (_, true) => "eteint", (true, _) => "pr", _ => "" }, f)).collect::<Vec<_>>()), Html::default())
    };
    let profiles: Vec<Html> = (0..4).map(|i| item_text(&format!("p{i}"), profile_name(Some(i)), if h.profile == Some(i) { "pf actif" } else { "pf" }, f)).collect();
    let others: Vec<Html> = h.others.iter().map(|(_, x)| item(&format!("pc:{}", x.id), html!("{}<b>{}</b><span>{}{}</span>", thumb(x), x.name, voyant(x.state.dot()), state_line(&x.state)), "pc", f)).collect();
    let slid = when(h.aside > 0.0 || h.dragged, || Html(format!(" style=\"translate:-{}px 0px{}\"", h.aside, if h.dragged { "" } else { ";transition:translate .32s var(--sortie)" })));
    let console = h.console.as_ref().map(|(name, state, pic)| item("ps5", html!("<span class=\"vg\">{}</span><b>{}</b><span>{}{}</span>", pic.as_ref().map(|p| html!("<img src=\"{}\"></img>", p)), name, voyant("veille"), state), "pc", f));
    html!(
        "<div class=\"t-ui {} {}\"><div class=\"t-page {} {}\">{}<div class=\"t-col\">{}<h1>{}</h1>{}<div class=\"t-act\">{}{}</div>{}{}</div>{}{}</div>{}</div>",
        match (&h.shelf, h.plain) { (Shelf::Hidden, _) => "sans-ti", (_, true) => "m-tv", _ => "" },
        if h.said.is_some() { "dit" } else { "" },
        if h.low { "bas" } else { "" },
        if silent { "muet" } else { "" },
        tv_top(f, h),
        state_row(h, "t-etat"),
        if nobody { tx("link.start.emptyHome.findYourComputers") } else { h.said.as_ref().map_or(&c.name, |x| &x.0) },
        // Au bureau, cette ligne est toujours là ; à la télé, quand elle explique un état propre (un ordinateur emprunté).
        if nobody { Some(html!("<p class=\"d2\">{}</p>", tx("link.start.emptyHome.withAKybernowAccountYour"))) } else { said.clone().or_else(|| h.said.as_ref().map(|x| html!("<p class=\"d2\">{}</p>", x.1))).or_else(|| problem(h, true)).or_else(|| (h.role == Role::Host && !c.display.is_empty() && matches!(c.state, State::Known(_) | State::Trouble(_))).then(|| html!("<p class=\"d2\">{}</p>", c.display))) },
        main,
        second,
        when(said.is_none() && !nobody && (h.commands.is_empty() || h.keeps_profiles), || html!("<div class=\"t-prof\" role=\"group\">{}</div>", profiles)),
        h.banner.as_ref().map(|b| banner(b, true, f)),
        tv_titles(h),
        // Seul, il n'a pas d'« autres ordinateurs ».
        when(!h.plain && !(others.is_empty() && console.is_none()), || html!("<section class=\"t-autres\"><h2>{}</h2><div class=\"t-rang\"{}>{}{}</div></section>", tx("link.tv.home.others"), slid, others, console)),
        when(!h.plain, || hints)
    )
}

/// La légende d'une télé : se déplacer, choisir, et « Maintenir : favori » sur un titre.
pub fn tv_hints(on_title: bool) -> Html {
    html!(
        "<div class=\"t-aide d2\"><span><kbd>{}</kbd><kbd>{}</kbd>{}</span><span><kbd class=\"r\"></kbd>{}</span>{}</div>",
        picto("retour"),
        picto("suite"),
        tx("link.tv.hints.move"),
        tx("link.tv.hints.select"),
        when(on_title, || html!("<span class=\"t-mt\"><kbd class=\"r m\"></kbd>{}</span>", tx("link.titles.maintenir")))
    )
}

// MARK: Ce qui s'ouvre par-dessus

/// Une surface ouverte : son voile, son contenu.
pub struct Layer {
    pub class: String,
    pub veil: bool,
    pub body: Html,
}

/// Une surface et son mouvement : ouverte ou refermée depuis `since`, née de la commande `from` (`a=menu`).
pub struct Shown<'a> {
    pub layer: Layer,
    pub since: f64,
    pub closing: bool,
    pub from: &'a str,
}

/// Les surfaces ouvertes, de la première à la dernière.
/// `dev` : `tele` pour les avis, dont la taille au salon tient à ce nom ; vide ailleurs.
pub fn layers(l: Vec<Shown>, dev: &str) -> Option<Html> {
    let one: Vec<Html> = l
        .into_iter()
        .map(|s| {
            let (veil, front) = if s.closing { ("devoile", "ferme") } else { ("voile", "ouvre") };
            let items = match s.layer.class.split(' ').next() { Some("tout") => "header>*,.tv-src,.t-src,.tu,.tt", Some("pal") => ".pal-q,h3,[role=option],footer", Some("menu") => ".sf-qui,.sf-li", _ => ".sf>*" };
            html!(
                "<div class=\"sf-v {}\" data-a=\"sfFerme\" data-mouv=\"{}\" data-t=\"{}\"></div><div class=\"sf {}\" data-k=\"{}\" data-mouv=\"{}\" data-t=\"{}\" data-de=\"{}\" data-items=\"{}\">{}{}</div>",
                if s.layer.veil { "" } else { "clair" }, veil, s.since, s.layer.class, s.layer.class, front, s.since, s.from, items, s.layer.body, when(!s.closing, || Html("<i class=\"m-front h\"></i>".into()))
            )
        })
        .collect();
    when(!one.is_empty(), || html!("<div class=\"sf-c\" data-dev=\"{}\">{}</div>", dev, one))
}

/// Un mot bref en bas de l'écran.
pub fn toast(icon: &str, text: &str, since: f64, closing: bool) -> Html {
    html!("<p class=\"sf-avis\" role=\"status\" data-mouv=\"{}\" data-t=\"{}\" data-items=\"none\">{}<span>{}</span>{}</p>", if closing { "ferme" } else { "ouvre" }, since, picto(icon), text, when(!closing, || Html("<i class=\"m-front h\"></i>".into())))
}

fn row(act: &str, icon: &str, text: &str) -> Html {
    html!("<button class=\"sf-li\" data-a=\"{}\">{}<span>{}</span></button>", act, picto(icon), text)
}

pub fn account_menu(accounts: &[(String, String)]) -> Layer {
    // Chaque compte a son nom et ses trois commandes ; la valeur dit lequel.
    let one = |i: usize, (name, mail): &(String, String)| {
        let row = |act: &str, icon: &str, text: &str| html!("<button class=\"sf-li\" data-a=\"{}\" data-v=\"{}\">{}<span>{}</span></button>", act, i, picto(icon), text);
        html!("<p class=\"sf-qui\"><b>{}</b><small>{}</small></p>{}{}{}", name, mail, row("autrecompte", "accounts", tx("link.home.accountMenu.switch")), row("gerercompte", "reglages", tx("link.home.accountMenu.manage")), row("deconnecter", "retour", tx("link.home.accountMenu.signOut")))
    };
    Layer { class: "menu hd".into(), veil: false, body: html!("{}", accounts.iter().enumerate().map(|(i, a)| one(i, a)).collect::<Vec<_>>()) }
}

pub fn add_menu() -> Layer {
    Layer { class: "menu bd".into(), veil: false, body: html!("{}{}{}", row("ajouter", "plus", tx("link.home.add")), row("rejoindre", "code", tx("link.home.join")), when(has(Fonction::EcranEnPlus), || row("ecran", "ecranplus", tx("link.titles.useAsDisplay.menu")))) }
}

/// « Tout voir » : la recherche, les origines, la grille.
#[derive(Clone, Debug, Default)]
pub struct All {
    /// Les titres se regardent seulement : pas d'étoile.
    pub looks: bool,
    pub computer: String,
    pub only_apps: bool,
    pub query: String,
    /// Clé et nom de chaque origine, « tout » en tête.
    pub sources: Vec<(String, String)>,
    pub source: String,
    pub titles: Vec<Title>,
    pub focus: String,
}

fn count(n: usize) -> String {
    if n == 1 { tx("link.titles.countOne").into() } else { txv("link.titles.count", &[("x", &n.to_string())]) }
}

pub fn star(t: &Title) -> Html {
    html!("<button class=\"fv\" data-a=\"favori\" data-v=\"{}\" aria-pressed=\"{}\" aria-label=\"{}\">{}</button>", t.id, t.favourite, txv(if t.favourite { "link.titles.retirer" } else { "link.titles.mettre" }, &[("t", &t.name)]), picto("etoile"))
}

pub fn all_desk(a: &All) -> Layer {
    let sources: Vec<Html> = a.sources.iter().map(|(k, n)| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"source\" data-v=\"{}\">{}</button>", *k == a.source, k, n)).collect();
    let grid = if a.titles.is_empty() {
        html!("<div class=\"tv-rien\"><b>{}</b>{}</div>", txv("link.titles.aucun", &[("q", a.query.trim())]), bt(tx("link.titles.effacer"), "efface", "", ""))
    } else {
        let l: Vec<Html> = a.titles.iter().map(|t| html!("<div class=\"tu\"><button class=\"ti\" data-a=\"titre\" data-v=\"{}\">{}<span class=\"ti-l\"><b>{}</b><small>{}</small></span></button>{}</div>", t.id, cover(t), t.name, t.source, when(!a.looks, || star(t)))).collect();
        html!("{}", l)
    };
    Layer {
        class: "tout".into(),
        veil: true,
        body: html!(
            "<header><div><h2>{}</h2><p class=\"d2\"><span>{}</span> · <span class=\"tv-nb\" role=\"status\">{}</span></p></div><label class=\"tv-q\">{}<input type=\"search\" data-a=\"cherchetitre\" placeholder=\"{}\" data-valeur=\"{}\"></label><button class=\"sf-x\" data-a=\"sfFerme\" aria-label=\"{}\">{}</button></header>{}<div class=\"tv-g\">{}</div>",
            tx(if a.only_apps { "link.titles.apps" } else { "link.titles.mixte" }),
            a.computer,
            count(a.titles.len()),
            picto("loupe"),
            tx("link.titles.chercher"),
            a.query,
            tx("link.start.common.close"),
            picto("non"),
            when(a.sources.len() >= 3, || html!("<div class=\"choix tv-src m-groupe\" role=\"radiogroup\">{}{}</div>", repere(), sources)),
            grid
        ),
    }
}

pub fn all_tv(a: &All) -> Layer {
    let f = a.focus.as_str();
    let sources: Vec<Html> = if a.sources.len() < 3 { Vec::new() } else { a.sources.iter().map(|(k, n)| item_text(&format!("src-{k}"), n, if *k == a.source { "pf actif" } else { "pf" }, f)).collect() };
    let grid = if a.titles.is_empty() {
        html!("<div class=\"tv-rien\"><b>{}</b>{}</div>", txv("link.titles.aucun", &[("q", a.query.trim())]), item_text("efface", tx("link.titles.effacer"), "", f))
    } else {
        let l: Vec<Html> = a.titles.iter().map(|t| tile(t, "tt gr", Some(&t.name), f)).collect();
        html!("{}", l)
    };
    Layer {
        class: "tout".into(),
        veil: true,
        body: html!(
            "<header><div><h2>{}</h2><p class=\"d2\">{} · <span class=\"tv-nb\" role=\"status\">{}</span></p></div><label class=\"tv-q\">{}<input type=\"search\" data-a=\"cherchetitre\" placeholder=\"{}\" data-valeur=\"{}\"></label></header><div class=\"t-src\" role=\"group\">{}</div><div class=\"tv-g\">{}</div><div class=\"t-aide d2\"><span><kbd>{}</kbd>{}</span><span><kbd class=\"r m\"></kbd>{}</span></div>",
            tx(if a.only_apps { "link.titles.apps" } else { "link.titles.mixte" }),
            a.computer,
            count(a.titles.len()),
            picto("loupe"),
            tx("link.titles.chercher"),
            a.query,
            sources,
            grid,
            picto("retour"),
            tx("link.tv.hints.back"),
            tx("link.titles.maintenir")
        ),
    }
}

/// Une réponse de la recherche.
#[derive(Clone, Debug)]
pub struct Hit {
    pub icon: HitIcon,
    pub name: String,
    pub detail: String,
    pub verb: String,
    /// Se voit sans s'ouvrir : `detail` dit pourquoi.
    pub shut: bool,
}

#[derive(Clone, Debug)]
pub enum HitIcon {
    Picto(&'static str),
    Block(Tint, bool),
    Cover(Title),
}

/// Le mot cherché, mis en valeur dans un nom.
fn marked(name: &str, q: &str) -> Html {
    let w = plain(q.trim());
    let c: Vec<char> = name.chars().collect();
    let of = |l: &[char]| l.iter().collect::<String>();
    // Une lettre peut en valoir deux (« œ ») : on avance jusqu'à couvrir le mot.
    let hit = (!w.is_empty()).then(|| (0..c.len()).find_map(|a| (a + 1..=c.len()).find(|b| plain(&of(&c[a..*b])).len() >= w.len()).filter(|b| plain(&of(&c[a..*b])).starts_with(&w)).map(|b| (a, b)))).flatten();
    match hit { Some((a, b)) => html!("{}<mark>{}</mark>{}", of(&c[..a]), of(&c[a..b]), of(&c[b..])), None => html!("{}", name) }
}

/// La recherche (Ctrl+K). `groups` : la clé du groupe et ses réponses.
pub fn palette(query: &str, groups: &[(&'static str, Vec<Hit>)], on: usize) -> Layer {
    let mut n = 0;
    let list_h: Vec<Html> = groups.iter().filter(|g| !g.1.is_empty()).map(|(g, l)| {
        let l: Vec<Html> = l.iter().map(|h| {
            let i = n;
            n += 1;
            let icon = match &h.icon { HitIcon::Picto(p) => picto(p), HitIcon::Block(t, on) => petit(*t, *on), HitIcon::Cover(t) => cover(t) };
            html!("<div role=\"option\" data-a=\"palva\" data-v=\"{}\" aria-selected=\"{}\" {}><span class=\"po-i\">{}</span><span class=\"po-n\"><b>{}</b>{}</span>{}</div>", i, i == on, if h.shut { Html("aria-disabled=\"true\"".into()) } else { Html::default() }, icon, marked(&h.name, query), when(!h.detail.is_empty(), || html!("<small>{}</small>", h.detail)), when(!h.shut, || html!("<span class=\"po-v\">{}<kbd>{}</kbd></span>", h.verb, enter())))
        }).collect();
        html!("<div role=\"group\"><h3>{}</h3>{}</div>", tx(&format!("link.titles.search.groupes.{g}")), l)
    }).collect();
    let body = if list_h.is_empty() { html!("<div class=\"pal-rien\"><b>{}</b><p>{}</p></div>", txv("link.titles.search.rien", &[("q", query.trim())]), tx("link.titles.search.rienT")) } else { html!("{}", list_h) };
    let keys = list("link.titles.search.touches");
    Layer {
        class: "pal".into(),
        veil: true,
        body: html!(
            "<label class=\"pal-q\">{}<input type=\"text\" data-a=\"cherche\" placeholder=\"{}\" data-valeur=\"{}\"></label><div role=\"listbox\" class=\"m-groupe\">{}{}</div><footer><span><kbd>↑</kbd><kbd>↓</kbd>{}</span><span><kbd>{}</kbd>{}</span><span><kbd>Esc</kbd>{}</span></footer>",
            picto("loupe"),
            tx("link.titles.search.champ"),
            query,
            when(!groups.is_empty(), repere),
            body,
            keys[0],
            enter(),
            keys[1],
            keys[2]
        ),
    }
}

/// La touche Entrée : son signe manque à la police, il se trace.
fn enter() -> Html {
    html!("<svg class=\"entree\" viewBox=\"0 0 10 12\"><path d=\"M8.500 3v4.500H1.800M4.200 5.100L1.800 7.500L4.200 9.900\"></path></svg>")
}

/// Une demande d'un autre appareil : devenir un écran, ou continuer la session ici.
pub struct Request<'a> {
    pub display: bool,
    pub computer: &'a str,
    pub from: &'a str,
    pub seconds: u32,
    /// Une vraie demande : la place qu'elle donne, et qui la fait, en toutes lettres.
    pub told: Option<(bool, &'a [String; 3])>,
    pub stops: &'a [String],
}

/// Les écrans de l'ordinateur, et celui-ci à côté.
fn beside(right: bool, fixed: bool) -> Html {
    html!(
        "<svg class=\"sf-pl {} {}\" viewBox=\"{}\"><g class=\"pc\"><rect x=\"86\" y=\"14\" width=\"62\" height=\"40\" rx=\"4\"></rect><rect x=\"152\" y=\"14\" width=\"62\" height=\"40\" rx=\"4\"></rect><path d=\"M117 54v9M104 63h26M183 54v9M170 63h26\"></path></g><g class=\"moi\"><path d=\"M4 0H62A4 4 0 0 1 66 4V36A4 4 0 0 1 62 40H4A4 4 0 0 1 0 36V4A4 4 0 0 1 4 0Z\"></path><path class=\"fa\" d=\"M64 1L20 40H62A4 4 0 0 0 66 36V4Z\"></path><path class=\"tr\" d=\"M65 0L20 40\"></path><path class=\"pi\" d=\"M33 40v9M20 49h26\"></path><text x=\"33\" y=\"67\" text-anchor=\"middle\">{}</text></g></svg>",
        if right { "dr" } else { "ga" },
        if fixed { "fixe" } else { "" },
        if !fixed { "0 8 300 80" } else if right { "80 8 214 80" } else { "6 8 214 80" },
        tx("link.titles.useAsDisplay.ici")
    )
}

pub fn request(r: &Request, place: Place, focus: &str) -> Layer {
    let k = if r.display { "ecran" } else { "suite" };
    let v = [("n", r.computer), ("a", r.from)];
    let art = if r.display { beside(r.told.is_none_or(|t| t.0), true) } else { html!("<div class=\"sf-pass\">{}<i></i>{}</div>", petit(Tint::Spectre, true), picto("ecran")) };
    let q = |s: &str| format!("link.titles.request.{s}");
    let b = if place == Place::Desk {
        html!("{}{}{}", bt(tx(&q("une")), "demUne", "pr gr", ""), bt(tx(&q("toujours")), "demToujours", "gr", ""), bt(tx(&q("non")), "demNon", "gr nu", ""))
    } else {
        html!("{}{}{}", item_text("demUne", tx(&q("une")), "pr", focus), item_text("demToujours", tx(&q("toujours")), "", focus), item_text("demNon", tx(&q("non")), "", focus))
    };
    // Dans le pied au bureau, sous les réponses à la télé : arrêter les demandes de cet appareil.
    let never = r.told.map(|_| crate::near::word("never", &[])).unwrap_or_default();
    let (line, row) = match place {
        _ if never.is_empty() => (Html::default(), Html::default()),
        Place::Desk => (html!("<br><button class=\"lien\" data-a=\"demJamais\"><span>{}</span></button>", never), Html::default()),
        _ => (Html::default(), html!("<div class=\"sf-bts\">{}</div>", item_text("demJamais", &never, "", focus))),
    };
    Layer {
        class: "dia dem".into(),
        veil: true,
        body: html!(
            "<div class=\"sf-t\">{}<h2>{}</h2><p>{}</p>{}<p class=\"d2\">{}</p></div><div class=\"sf-bts trois\">{}</div>{}<p class=\"sf-pied\">{}{}<br><span class=\"sf-delai\">{}</span></p>",
            art,
            r.told.map_or_else(|| txv(&q(k), &v), |t| t.1[0].clone()),
            r.told.map_or_else(|| txv(&q(&format!("{k}T")), &v), |t| t.1[1].clone()),
            r.stops.iter().map(|s| html!("<p class=\"cesse\">{}</p>", s)).collect::<Vec<_>>(),
            r.told.map_or_else(|| txv(&q("par"), &v), |t| t.1[2].clone()),
            b,
            row,
            txv(&q("toujoursT"), &v),
            line,
            txv(&q("delai"), &[("s", &r.seconds.to_string())])
        ),
    }
}

/// « Utiliser cet appareil comme écran » : l'ordinateur, la place.
pub fn as_display(computers: &[Computer], on: &str, right: bool, place: Place, focus: &str) -> Layer {
    let q = |s: &str| format!("link.titles.useAsDisplay.{s}");
    let sides = list(&q("cotes"));
    let body = if place == Place::Desk {
        let l: Vec<Html> = computers.iter().map(|c| html!("<button role=\"radio\" aria-checked=\"{}\" data-a=\"ecOrdi\" data-v=\"{}\" {}>{}<span><b>{}</b><small>{}</small></span></button>", c.id == on, c.id, if c.state.dark() { Html("disabled=\"\"".into()) } else { Html::default() }, petit(c.tint, !c.state.dark()), c.name, state_line(&c.state))).collect();
        html!("<div class=\"sf-ordis\" role=\"radiogroup\">{}</div><div class=\"sf-cote\">{}{}</div><div class=\"sf-bts\">{}{}</div>", l, beside(right, false), choix(tx(&q("place")), &sides, Some(right as usize), "ecCote", ""), bt(tx(&q("add")), "ecGo", "pr gr", ""), bt(tx(&q("annuler")), "sfFerme", "gr", ""))
    } else {
        let l: Vec<Html> = computers.iter().filter(|c| !c.state.dark()).map(|c| item(&format!("eo-{}", c.id), html!("{}<b>{}</b>", petit(c.tint, true), c.name), if c.id == on { "or actif" } else { "or" }, focus)).collect();
        let s: Vec<Html> = sides.iter().enumerate().map(|(i, t)| item_text(&format!("ep-{i}"), t, if i == right as usize { "pf actif" } else { "pf" }, focus)).collect();
        html!("<div class=\"sf-ordis\">{}</div><h3>{}</h3><div class=\"sf-cote\">{}{}</div><div class=\"sf-bts\">{}{}</div>", l, tx(&q("place")), beside(right, false), s, item_text("ecGo", tx(&q("add")), "pr", focus), item_text("fermer", tx(&q("annuler")), "", focus))
    };
    Layer { class: "dia".into(), veil: true, body: html!("<h2>{}</h2><p>{}</p><h3>{}</h3>{}", tx(&q("titre")), tx(&q("texte")), tx(&q("ordi")), body) }
}

/// Pendant que cet appareil est un écran : l'image seule, un mot et « Arrêter ». `leaving` : il s'en va, et pourquoi.
pub fn being_display(computer: &str, right: bool, leaving: Option<&str>, place: Place) -> Html {
    let said = leaving.map_or_else(|| crate::textes::owned(if right { "link.titles.useAsDisplay.shown.1" } else { "link.titles.useAsDisplay.shown.0" }, computer), String::from);
    html!(
        "<div class=\"sf-ecran\"><div class=\"sf-ep\" role=\"group\"><p role=\"status\">{}<span>{}</span></p>{}</div></div>",
        voyant(""),
        said,
        when(leaving.is_none(), || html!("<button class=\"{}\" data-a=\"stop\" data-id=\"stop\"><span>{}</span></button>", if place == Place::Desk { "bt" } else { "t-it vu" }, tx("link.titles.useAsDisplay.stop")))
    )
}

// MARK: Connexion et fin

/// Les trois étapes d'une connexion. `at` : celle en cours ; `slow` : elle dure ; `restarting` : la Station redémarre.
#[derive(Clone, Copy, Debug, Default)]
pub struct Steps {
    pub at: usize,
    pub slow: bool,
    pub restarting: bool,
    /// Où en est la lumière dans la marque, de 0 à 1 ; `None` : au repos.
    pub light: Option<f32>,
}

pub fn steps(s: &Steps, names: &[(&str, &str)]) -> Html {
    let l: Vec<Html> = names.iter().enumerate().map(|(i, (name, long))| {
        let on = i == s.at;
        let small = if !on { "" } else if s.restarting { tx("link.titles.cx.red") } else if s.slow { long } else { "" };
        html!(
            "<li class=\"{}\"><svg class=\"cx-m\" viewBox=\"-2 -2 52 52\"><path class=\"cx-a\" d=\"M7 0L42.275 0A1.2 1.2 0 0 1 43.123 2.049L2.049 43.123A1.2 1.2 0 0 1 0 42.275L0 7A7 7 0 0 1 7 0Z\"></path><path class=\"cx-a cx-b\" d=\"M48 5.725L48 41A7 7 0 0 1 41 48L5.725 48A1.2 1.2 0 0 1 4.877 45.951L45.951 4.877A1.2 1.2 0 0 1 48 5.725Z\"></path><path class=\"cx-r\" d=\"M4.500 43.500L43.500 4.500\"></path><path class=\"cx-t\" d=\"M4.500 43.500L43.500 4.500\" style=\"stroke-dashoffset:{}\"></path></svg><span><b>{}</b><small class=\"{}\">{}</small></span></li>",
            if i < s.at { "fait" } else if on { "la" } else { "" },
            s.light.map_or(26.0, |l| 26.0 - 88.0 * l),
            if on && s.restarting { tx("link.connection.restarting") } else { name },
            if small.is_empty() { "" } else { "la" },
            small
        )
    }).collect();
    html!("<ol class=\"cx\">{}</ol>", l)
}

pub fn computer_steps() -> Vec<(&'static str, &'static str)> {
    let long = list("link.titles.cx.long");
    ["display", "connect", "frames"].iter().zip(long).map(|(k, l)| (tx(&format!("link.connection.steps.{k}.text")), l)).collect()
}

/// La connexion en cours. `title` : le titre que l'on ouvre.
pub fn connecting(name: &str, title: Option<&str>, s: &Steps, names: &[(&str, &str)], place: Place, wide: bool) -> Html {
    let sub = title.map(|_| html!("<small>{}</small>", named("link.titles.sur", name)));
    let head = title.unwrap_or(name);
    let wide = if wide { "sans-ti" } else { "" };
    if place == Place::Desk {
        html!("<div class=\"l-ui {}\" data-mode=\"connexion\">{}<div class=\"etapes l-col\"><b>{}</b>{}{}{}</div></div>", wide, window_bar(), head, sub, steps(s, names), bt(tx("link.connection.cancel"), "annuler", "", ""))
    } else {
        html!("<div class=\"t-ui {}\"><div class=\"t-col etapes\"><h1>{}</h1>{}{}<button class=\"t-ann\" data-a=\"annuler\"><kbd>{}</kbd>{}</button></div></div>", wide, head, sub, steps(s, names), picto("retour"), tx("link.connection.cancel"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_mot_cherche_se_voit_dans_le_nom() {
        assert_eq!(marked("Le Cœur", "oeu").0, "Le C<mark>œu</mark>r");
        assert_eq!(marked("Épopée", "epo").0, "<mark>Épo</mark>pée");
        assert_eq!((marked("Potager", "xy").0, marked("Potager", " ").0), ("Potager".into(), "Potager".into()));
        assert_eq!(profile_name(Some(9)), profile_name(None), "un profil inconnu est « Personnalisé »");
    }
}
