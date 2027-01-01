//! Une console PlayStation : son accueil, sa connexion, la fin d'une partie, à l'ordinateur et à la télé ; puis ce qui s'ouvre
//! par-dessus : quel compte, associer, comptes et consoles, envoyer, recevoir. Ses réglages sont dans [`super::consoles_reglages`].
//! Un ordinateur est un cube, une console une stèle, d'une teinte à elle : le bloc ([`crate::appli`]) la dessine.

use super::accueil::{Computer, Layer, State, Steps, connecting, steps, thumb};
use super::consoles_reglages::Prefs;
use super::{Place, Tint, bt, btv, petit, picto, picto_c, voyant, when, window_bar};
use crate::cristal::Html;
use crate::html;
use crate::i18n::{english, tr};
use crate::textes::{tx, txv};

/// Où en est une console, vue d'ici.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Power {
    #[default]
    Searching,
    On,
    Rest,
    Offline,
    /// Hors de chez soi : une Station fait le lien, par le relais.
    Away,
}

impl Power {
    /// Sa stèle est éteinte.
    pub fn dark(self) -> bool {
        matches!(self, Power::Rest | Power::Offline | Power::Searching)
    }
    fn dot(self) -> &'static str {
        match self { Power::Rest => "veille", Power::Offline | Power::Searching => "eteint", _ => "" }
    }
    pub fn text(self) -> &'static str {
        tx(match self {
            Power::Searching => "games.common.searching",
            Power::On => "games.common.on",
            Power::Rest => "games.common.inRestMode",
            Power::Offline => "games.common.offline",
            Power::Away => "games.common.awayFromHome",
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// À combien de consoles il est associé.
    pub consoles: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Console {
    pub id: String,
    pub name: String,
    pub ps4: bool,
    pub power: Power,
    /// Les comptes associés, dans l'ordre ; aucun : elle est seulement vue sur le réseau.
    pub accounts: Vec<Account>,
    /// Celui de la prochaine partie.
    pub account: usize,
    /// Le jeu ouvert.
    pub game: Option<String>,
    /// La Station qui fait le lien, hors de chez soi.
    pub via: String,
    pub picture: Option<String>,
    pub thumb: Option<String>,
    /// Le HDR de la prochaine partie ; `None` : cet écran, ou cette console, ne le fait pas.
    pub hdr: Option<bool>,
    pub prefs: Prefs,
    /// Ce qui n'a pas marché, à la place de la phrase d'état.
    pub said: Option<String>,
}

impl Console {
    pub fn paired(&self) -> bool {
        !self.accounts.is_empty()
    }
    pub fn model(&self) -> &'static str {
        if self.ps4 { "PS4" } else { "PS5" }
    }
    fn word(&self) -> &'static str {
        if self.paired() { self.power.text() } else { tx("games.common.onYourNetwork") }
    }
    fn dot(&self) -> &'static str {
        if self.paired() { self.power.dot() } else { "" }
    }
    fn phrase(&self) -> String {
        if !self.paired() { return tx("games.common.kybernowFoundItAtHome").into() }
        match self.power {
            Power::On => self.game.as_ref().map_or_else(|| tx("games.common.theConsolesHomeScreenIs").into(), |j| txv("games.common.isOpenOnTheConsole", &[("j", j)])),
            Power::Rest => tx("games.common.itWakesUpWhenYou").into(),
            Power::Offline => tx("games.common.itIsOffOrNot").into(),
            Power::Away => txv("games.common.connectsYouToItThrough", &[("m", &self.via)]),
            Power::Searching => String::new(),
        }
    }
    /// Le bouton principal : son texte, ce qu'il demande, son signe.
    fn main(&self) -> (&'static str, &'static str, &'static str) {
        if self.paired() && self.power == Power::Offline { return (tx("games.common.tryAgain"), "reessaie", "update") }
        if !self.paired() { return (tx("games.common.pair"), "associer", "") }
        (tx(if self.power == Power::Rest { "games.common.wakeAndPlay" } else { "games.common.play" }), "jouer", "")
    }
}

/// Un appareil du réseau qui attend un envoi.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub tv: bool,
}

/// Tout ce que l'app sait des consoles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Consoles {
    pub list: Vec<Console>,
    /// Les comptes PlayStation Network de cet appareil.
    pub accounts: Vec<Account>,
    /// Ceux qui attendent un envoi.
    pub devices: Vec<Device>,
    /// La page de Sony s'ouvre dans le navigateur de l'ordinateur : l'adresse où elle mène se colle ici.
    pub browser: bool,
    /// Une console peut aussi se chercher à son adresse (par un VPN).
    pub address: bool,
    /// « Envoyer à un appareil » se propose aussi à la télé.
    pub send: bool,
}

/// La stèle d'une console, en petit.
pub fn little(on: bool, class: &str) -> Html {
    html!("<i class=\"g-ps {} {}\"><i></i><i></i></i>", if on { "" } else { "eteint" }, class)
}

/// Un ordinateur à la suite d'une console : sa place dans la liste de l'app.
pub type Near = (usize, Computer);

fn near_text(c: &Computer) -> String {
    match &c.state { State::Waking(_) => tx("link.home.states.waking").into(), s => s.text() }
}

fn others(c: &Console, all: &Consoles, near: &[Near]) -> Html {
    let pc: Vec<Html> = near.iter().take(2).map(|(_, x)| html!("<button data-a=\"pc\" data-v=\"{}\">{}<span><b>{}</b><small>{}{}</small></span></button>", x.id, thumb(x), x.name, voyant(x.state.dot()), near_text(x))).collect();
    let ps: Vec<Html> = next_consoles(c, all, pc.len()).map(|x| {
        html!("<button data-a=\"console\" data-v=\"{}\"><span class=\"vg g-vg\">{}{}</span><span><b>{}</b><small>{}{}</small></span></button>", x.id, x.thumb.as_ref().map(|t| html!("<img src=\"{}\"></img>", t)), little(true, ""), x.name, voyant(x.dot()), x.word())
    }).collect();
    html!("<div class=\"l-autres\">{}{}</div>", pc, ps)
}

/// Les autres consoles, en commençant par la suivante : de l'une à l'autre, toutes s'atteignent. Trois places avec les
/// ordinateurs.
fn next_consoles<'a>(c: &Console, all: &'a Consoles, computers: usize) -> impl Iterator<Item = &'a Console> {
    let (at, n) = (all.list.iter().position(|x| x.id == c.id).unwrap_or(0), all.list.len());
    (1..n.max(1)).map(move |i| &all.list[(at + i) % n]).take(3usize.saturating_sub(computers))
}

fn said(c: &Console) -> Html {
    c.said.as_ref().map_or_else(|| html!("<p class=\"d2 g-ph\">{}</p>", c.phrase()), |t| html!("<p class=\"g-ph l-pb\" role=\"alert\">{}</p>", t))
}

/// L'accueil d'une console, à l'ordinateur.
pub fn desk(c: &Console, all: &Consoles, near: &[Near], searching: bool) -> Html {
    let (text, act, icon) = c.main();
    let account = when(c.accounts.len() > 1 && c.power != Power::Offline, || {
        let n = c.accounts.get(c.account).map_or("", |a| a.name.as_str());
        html!("<button class=\"bt gr g-cpt\" data-a=\"quel\" aria-haspopup=\"menu\" aria-label=\"{}\">{}<span>{}</span>{}</button>", txv("games.common.accountForTheGame", &[("c", n)]), picto("accounts"), n, picto("bas"))
    });
    let chips = when(c.paired(), || {
        html!(
            "<div class=\"g-puces\"><button data-a=\"reglages\" data-v=\"image\">{}<span>{}</span></button>{}</div>",
            picto("ecran"),
            tx(if c.prefs.custom() { "games.common.pictureCustom" } else { "games.common.pictureAuto" }),
            c.hdr.filter(|_| !c.ps4).map(|on| html!("<button role=\"switch\" aria-checked=\"{}\" data-a=\"hdr\">{}<span>{}</span></button>", on, picto(if on { "ok" } else { "plus" }), tx("games.common.hdr")))
        )
    });
    html!(
        "{}<div class=\"l-col g-col\"><p class=\"l-etat\">{}<b>{}</b><span class=\"d2\">{}</span></p><h1>{}</h1>{}<div class=\"l-act\">{}{}{}</div>{}</div><div class=\"l-bas\"><h2 class=\"sr\">{}</h2>{}{}</div><div class=\"l-haut\">{}{}</div>",
        window_bar(),
        voyant(c.dot()),
        c.word(),
        c.model(),
        c.name,
        said(c),
        super::bt_off(if searching { tx("games.common.searching") } else { text }, act, "pr gr", icon, searching),
        account,
        when(c.paired(), || bt(tx("games.common.consoleSettings"), "reglages", "gr", "")),
        chips,
        tx("games.common.yourComputersAndConsoles"),
        others(c, all, near),
        bt(tx("games.common.addAComputerOrA"), "ajouter", "nu l-plus", "plus"),
        bt(tx("games.common.accountsAndConsoles"), "liste", "nu", "pad"),
        // Sans ordinateur, il n'y a pas d'autre page où trouver les réglages de l'app.
        when(near.is_empty(), || bt(tx("link.home.settings"), "reglagesapp", "nu", "reglages"))
    )
}

/// Un élément de la télé.
fn it(text: &str, act: &str, value: &str, class: &str, icon: &str) -> Html {
    html!("<button class=\"t-it {}\" data-a=\"{}\" data-v=\"{}\">{}{}</button>", class, act, value, when(!icon.is_empty(), || picto(icon)), text)
}

/// La même page, en grand.
pub fn tv(c: &Console, all: &Consoles, near: &[Near], searching: bool) -> Html {
    let (text, act, _) = c.main();
    let pc: Vec<Html> = near.iter().take(2).map(|(_, x)| html!("<button class=\"t-it\" data-a=\"pc\" data-v=\"{}\">{}<span>{}</span></button>", x.id, petit(x.tint, !x.state.dark()), x.name)).collect();
    let ps: Vec<Html> = next_consoles(c, all, pc.len()).map(|x| html!("<button class=\"t-it\" data-a=\"console\" data-v=\"{}\">{}<span>{}</span></button>", x.id, little(true, ""), x.name)).collect();
    html!(
        "<div class=\"g-tl\"><p class=\"t-etat\">{}<b>{}</b><span class=\"d2\">{}</span></p><h1>{}</h1>{}<div class=\"t-act\">{}{}{}</div></div><div class=\"g-tb\">{}</div><section class=\"g-t3\"><h2>{}</h2><div>{}{}{}</div></section>",
        voyant(c.dot()),
        c.word(),
        c.model(),
        c.name,
        c.said.as_ref().map_or_else(|| html!("<p class=\"d2\">{}</p>", c.phrase()), |t| html!("<p class=\"l-pb\" role=\"alert\">{}</p>", t)),
        it(if searching { tx("games.common.searching") } else { text }, act, "", "pr", ""),
        when(c.accounts.len() > 1, || it(&c.accounts.get(c.account).map_or(String::new(), |a| a.name.clone()), "comptesuivant", "", "", "accounts")),
        when(c.paired(), || it(tx("games.common.consoleSettings"), "reglages", "", "", "")),
        it(tx("games.accounts.receiveFromAnotherDevice"), "recevoir", "", "ac", "telecharger"),
        tx("games.common.yourComputersAndConsoles"),
        pc,
        ps,
        when(near.is_empty(), || html!("{}{}", it(tx("link.tv.home.add"), "ajouter", "", "", "plus"), it(tx("link.tv.home.settings"), "reglagesapp", "", "", "reglages")))
    )
}

/// Les étapes d'une connexion ; en veille, la console se réveille d'abord.
pub fn console_steps(asleep: bool) -> Vec<(&'static str, &'static str)> {
    let l = [("games.common.wakingTheConsole", "0"), ("games.common.connectingToTheConsole", "1"), ("games.common.firstFrames", "2")];
    l.into_iter().skip(!asleep as usize).map(|(k, n)| (tx(k), tx(&format!("link.titles.cx.console.{n}")))).collect()
}

/// La connexion en cours, sans son cadre (bureau), ou l'écran entier (télé).
pub fn joining(c: &Console, asleep: bool, s: &Steps, place: Place) -> Html {
    let names = console_steps(asleep);
    if place != Place::Desk { return connecting(&c.name, None, s, &names, place, true) }
    html!("{}<div class=\"etapes l-col g-col g-et\"><b>{}</b>{}{}</div>", window_bar(), c.name, steps(s, &names), bt(tx("games.common.cancel"), "annuler", "", ""))
}

/// La partie est finie. `rest` : la console se met en veille.
pub fn over(rest: bool, place: Place) -> Html {
    let (t, x) = (tx("games.common.gameEnded"), tx(if rest { "games.common.theConsoleIsGoingInto" } else { "games.common.theConsoleStaysOn" }));
    let (again, home) = (tx(if rest { "games.common.wakeAndPlay" } else { "games.common.resumeTheGame" }), tx("games.common.backToHome"));
    if place != Place::Desk {
        return html!("<div class=\"g-tl\"><h1>{}</h1><p class=\"d2\">{}</p><div class=\"t-act\">{}{}</div></div>", t, x, it(again, "jouer", "", "pr", ""), it(home, "accueil", "", "", ""));
    }
    html!("{}<div class=\"l-col fin g-col g-et neuf\"><h1>{}</h1><p class=\"d2\">{}</p><div class=\"l-act\">{}{}</div></div>", window_bar(), t, x, bt(again, "jouer", "pr gr", ""), bt(home, "accueil", "gr", ""))
}

// MARK: Ce qui s'ouvre par-dessus

/// Une feuille : associer (compte, puis code), comptes et consoles, envoyer, recevoir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    /// Avec quel compte.
    #[default]
    Which,
    /// Le compte Sony, l'attente de sa page, l'identifiant à la main.
    SignIn,
    Wait,
    ByHand,
    /// Le code de la console, le compte qu'elle refuse, c'est fait.
    Code,
    Refused,
    Paired,
    List,
    /// Renommer un compte ; le retirer, avec ses consoles.
    Rename,
    Remove,
    /// Envoyer : à qui, le code affiché là-bas, c'est parti.
    Send,
    SendCode,
    Sent,
    Receive,
    Received,
}

impl Sheet {
    /// Ses dimensions : associer d'un côté, les comptes de l'autre.
    pub fn pairing(self) -> bool {
        matches!(self, Sheet::Which | Sheet::SignIn | Sheet::Wait | Sheet::ByHand | Sheet::Code | Sheet::Refused | Sheet::Paired)
    }
}

/// Ce qui n'a pas marché dans une feuille.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snag {
    /// L'identifiant du compte n'a pas pu être lu.
    Unread,
    /// Le code est refusé (celui de la console, ou celui de l'autre appareil).
    Code,
    /// La console, ou l'autre appareil, ne répond pas.
    Silent,
}

/// Ce qui se lit et se tape dans une feuille.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    /// Le compte choisi, ou le nom tapé à la main.
    pub account: String,
    /// Le compte que l'on renomme.
    pub renamed: String,
    pub id: String,
    pub name: String,
    pub code: String,
    /// L'adresse où la page de Sony a mené.
    pub address: String,
    pub snag: Option<Snag>,
    pub busy: bool,
    /// L'appareil à qui l'on envoie.
    pub device: String,
    /// Le code de cet appareil, et ce qu'il lui reste (« 5:00 ») ; vide : il a expiré.
    pub shown: String,
    pub left: String,
    /// Ce qui a été reçu : comptes, consoles ; la première qui est prête.
    pub got: (usize, usize),
    pub ready: String,
    /// La feuille s'est ouverte d'elle-même : « Fermer » au lieu de « Retour ».
    pub alone: bool,
}

pub fn digits(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Un code tapé, coupé en deux : « 4096 1873 », « 482 913 ».
pub fn halves(s: &str, half: usize) -> String {
    let d: String = digits(s).chars().take(half * 2).collect();
    if d.len() > half { format!("{} {}", &d[..half], &d[half..]) } else { d }
}

/// « 2 comptes et 1 console »
fn count(accounts: usize, consoles: usize) -> String {
    let n = |n: usize, one: &str, more: &str| format!("{n} {}", if n < 2 && (n == 1 || !english()) { one } else { more });
    format!("{} {} {}", n(accounts, tr("compte", "account"), tr("comptes", "accounts")), tr("et", "and"), n(consoles, "console", "consoles"))
}

/// Un champ d'une feuille.
fn field(id: &str, label: &str, value: &str, class: &str, hint: &str, note: Option<Html>) -> Html {
    html!("<label class=\"champ {}\"><span>{}</span><input data-nom=\"{}\" data-ch=\"{}\" data-a=\"champ\" data-v=\"{}\" type=\"text\" data-valeur=\"{}\" class=\"{}\" placeholder=\"{}\">{}</label>", class, label, label, id, id, value, if id == "nom" { "" } else { "mono" }, hint, note)
}

/// La fenêtre de Sony, dessinée : ce que l'on y tape reste chez Sony.
fn sony() -> Html {
    html!("<div class=\"g-ill\"><div class=\"g-fsony\"><header><i></i><i></i><i></i><span>{}{}</span></header><p>{}</p><i class=\"ch\"></i><p>{}</p><i class=\"ch pw\">••••••••••</i><i class=\"go\"></i></div></div>", picto("cadenas"), tx("games.pairing.sonysPage"), tx("games.pairing.emailAddress"), tx("games.pairing.password"))
}

/// Le chemin à suivre sur la console, et le code qu'elle montre.
fn screen() -> Html {
    let l: Vec<Html> = (0..4).map(|i| html!("<li style=\"--i:{}\">{}</li>", i, tx(&format!("games.pairing.consoleSteps.{i}")))).collect();
    html!("<div class=\"g-ill\"><div class=\"g-ftv\"><p>{}</p><ol>{}</ol><div class=\"g-fco\"><b>4096</b><b>1873</b></div></div></div>", tx("games.pairing.onTheConsole"), l)
}

/// Les chiffres, pour une télécommande ou une manette.
fn keypad() -> Html {
    let l: Vec<Html> = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "", "0", "<"].iter().map(|x| if x.is_empty() { Html("<span></span>".into()) } else { html!("<button class=\"t-it\" data-a=\"chiffre\" data-v=\"{}\">{}</button>", x, if *x == "<" { picto("retour") } else { html!("{}", x) }) }).collect();
    html!("<div class=\"q-pave\" role=\"group\">{}</div>", l)
}

fn part(n: usize) -> Html {
    html!("<p class=\"g-et1\">{}</p>", txv("games.pairing.of2", &[("x", &n.to_string())]))
}
fn choice(act: &str, value: &str, icon: &str, text: &str, more: bool) -> Html {
    html!("<button class=\"sf-li\" data-a=\"{}\" data-v=\"{}\">{}<span>{}</span>{}</button>", act, value, picto(icon), text, when(more, || picto("suite")))
}
fn main_bt(text: &str, act: &str, off: bool) -> Html {
    super::bt_off(text, act, "pr", "", off)
}
fn error(t: &str) -> Html {
    html!("<p class=\"p-err\" role=\"alert\">{}</p>", t)
}

/// Les comptes qui peuvent encore s'associer à cette console.
pub fn free_accounts<'a>(c: Option<&'a Console>, all: &'a Consoles) -> impl Iterator<Item = &'a Account> {
    all.accounts.iter().filter(move |a| c.is_none_or(|c| c.accounts.iter().all(|x| x.id != a.id)))
}

/// Une feuille. `t`, `back` : elle vient de changer (à cette heure, en revenant), et son contenu entre.
pub fn sheet(v: Sheet, c: Option<&Console>, all: &Consoles, e: &Entry, place: Place, change: Option<(f64, bool)>) -> Layer {
    let desk = place == Place::Desk;
    let n = c.map_or("", |c| c.name.as_str());
    let cancel = || bt(tx("games.common.cancel"), "sfFerme", "", "");
    let close = |class: &str| bt(tx("games.common.close"), "sfFerme", class, "");
    let back = |act: &str| bt(tx("games.common.back"), act, "", "");
    let who = |k: &str| txv(k, &[("a", &e.device)]);
    let enter = |items: &str| change.map_or(Html::default(), |(t, back)| html!("data-mouv=\"passe\" data-t=\"{}\" data-sens=\"{}\" data-items=\"{}\"", t, if back { -1 } else { 1 }, items));
    let hand = || html!("<button class=\"lien\" data-a=\"alamain\"><span>{}</span></button>", tx("games.pairing.enterTheIdByHand"));
    if v.pairing() {
        let (left, right) = match v {
            Sheet::Which => {
                let l: Vec<Html> = free_accounts(c, all).map(|a| choice("prend", &a.id, "accounts", &a.name, true)).collect();
                (sony(), html!("<h2>{}</h2><p>{}</p><div class=\"g-qui\">{}{}</div><div class=\"sf-bts\">{}</div>", tx("games.common.whichAccount"), txv("games.pairing.pair", &[("n", n)]), l, choice("vasony", "", "plus", tx("games.pairing.addAnAccount"), false), cancel()))
            }
            // Une télé n'ouvre pas la page de Sony : le compte vient d'un autre appareil, ou se tape.
            Sheet::SignIn if !desk => (html!("<div class=\"g-ill g-illp\">{}</div>", little(true, "gr")), html!(
                "<h2>{}</h2><p>{}</p>{}<div class=\"sf-bts\">{}{}</div>{}",
                tx("games.pairing.addAnAccount"), tx("games.accounts.accountsAndPairedConsolesTravel"), when(e.snag == Some(Snag::Unread), || error(tx("games.pairing.couldntReadTheAccountId"))),
                main_bt(tx("games.accounts.receiveFromAnotherDevice"), "recevoir", false), cancel(), hand()
            )),
            Sheet::SignIn => (sony(), html!(
                "{}<h2>{}</h2><p>{}</p><ul class=\"g-lit\"><li>{}{}</li><li>{}{}</li></ul>{}<div class=\"sf-bts\">{}{}</div>{}",
                part(1), tx("games.pairing.signInToYourPlaystation"), tx("games.pairing.sonysPageOpensInIts"), picto("oeil2"), tx("games.pairing.theAccountsIdAndOnline"), picto("cadenas"), tx("games.pairing.yourPasswordYouTypeIt"),
                when(e.snag == Some(Snag::Unread), || error(tx("games.pairing.couldntReadTheAccountId"))),
                main_bt(tx("games.pairing.signInToPlaystationNetwork"), "sony", false),
                cancel(), hand()
            )),
            Sheet::Wait if all.browser => (sony(), html!(
                "{}<h2>{}</h2><p>{}</p>{}{}<div class=\"sf-bts\">{}{}</div>{}",
                part(1), tx("games.pairing.signInToYourPlaystation"),
                tr("La page de Sony est ouverte dans votre navigateur. Une fois connecté, copiez l'adresse de la page où vous arrivez, et collez-la ici.", "Sony's page is open in your browser. Once signed in, copy the address of the page you land on, and paste it here."),
                field("adr", tr("Adresse de la page de Sony", "Sony page address"), &e.address, if e.snag.is_some() { "faux" } else { "" }, "https://", None),
                when(e.snag.is_some(), || error(tx("games.pairing.couldntReadTheAccountId"))),
                main_bt(tx("games.common.continue"), "adrok", e.address.trim().is_empty() || e.busy), bt(tx("games.pairing.openSonysPageAgain"), "sony", "nu", ""), hand()
            )),
            Sheet::Wait => (sony(), html!("{}<h2>{}</h2><i class=\"g-att\"></i><div class=\"sf-bts\">{}{}</div>{}", part(1), tx("games.pairing.signInInThePlaystation"), bt(tx("games.pairing.openSonysPageAgain"), "sony", "", ""), bt(tx("games.common.cancel"), "sfFerme", "nu", ""), hand())),
            Sheet::ByHand => (sony(), html!(
                "{}<h2>{}</h2>{}{}<div class=\"sf-bts\">{}{}</div>",
                part(1), tx("games.pairing.enterTheIdByHand"),
                field("id", tx("games.pairing.accountId"), &e.id, "", "", None),
                field("nom", tx("games.pairing.name"), &e.name, "", "", Some(html!("<small class=\"d2\">{}</small>", tx("games.pairing.toRecogniseItInThe")))),
                main_bt(tx("games.common.continue"), "mainok", e.busy), back("vasony")
            )),
            Sheet::Code => {
                let bad = e.snag.map(|s| tx(if s == Snag::Silent { "games.pairing.theConsoleIsntAnsweringKeep" } else { "games.pairing.codeRefusedItChangesEvery" }));
                (if desk { screen() } else { html!("<div class=\"g-ill\">{}</div>", keypad()) }, html!(
                    "<p class=\"g-et1\">{} · {}</p><h2>{}</h2>{}{}<p class=\"{}\" role=\"status\">{}</p><div class=\"sf-bts\">{}{}</div>",
                    txv("games.pairing.of2", &[("x", "2")]), txv("games.pairing.account", &[("c", &e.account)]), tx("games.pairing.enterTheCodeShownBy"),
                    when(!desk, || html!("<p>{}</p>", (0..4).map(|i| tx(&format!("games.pairing.consoleSteps.{i}"))).collect::<Vec<_>>().join(" › "))),
                    field("code", tx("games.pairing.n8DigitCode"), &halves(&e.code, 4), if bad.is_some() { "g-code faux" } else { "g-code" }, "0000 0000", None),
                    if bad.is_some() { "p-err" } else { "d2" }, bad.unwrap_or(tx("games.pairing.itChangesEvery5Minutes")),
                    main_bt(tx(if e.busy { "games.pairing.pairing" } else { "games.pairing.pair2" }), "codeok", digits(&e.code).len() < 8 || e.busy), back("vaqui")
                ))
            }
            Sheet::Refused => (screen(), html!("<p class=\"g-et1\">{}</p><h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}{}</div>", txv("games.pairing.account", &[("c", &e.account)]), tx("games.pairing.theConsoleRefusesThisAccount"), tx("games.pairing.checkThatThisAccountIs"), main_bt(tx("games.pairing.pickAnotherAccount"), "vaqui", false), close(""))),
            _ => (html!("<div class=\"g-ill g-illp\">{}</div>", little(true, "gr")), html!("<h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}{}</div>", txv("games.pairing.isPaired", &[("n", n)]), txv("games.pairing.canPlayOnItFrom", &[("c", &e.account)]), main_bt(tx("games.common.play"), "jouer", false), bt(tx("games.pairing.later"), "sfFerme", "", ""))),
        };
        return Layer { class: "g-sf g-as".into(), veil: true, body: html!("{}<div class=\"g-dr\" {}>{}</div>", left, enter(".g-dr>*"), right) };
    }
    let one = |inner: Html| html!("<div class=\"g-cp g-1\" {}>{}</div>", enter(".g-cp>*"), inner);
    let body = match v {
        Sheet::List => {
            let accounts: Vec<Html> = all.accounts.iter().map(|a| {
                let k = if a.consoles == 1 { tx("games.accounts.n1Console").to_string() } else if a.consoles == 2 { tx("games.accounts.n2Consoles").to_string() } else { tr("{n} consoles", "{n} consoles").replace("{n}", &a.consoles.to_string()) };
                html!("<li>{}<div><b>{}</b><small>{}</small></div>{}{}</li>", picto("accounts"), a.name, k, btv(tx("games.accounts.rename"), "renommer", &a.id, "nu pt", ""), btv(tx("games.accounts.remove"), "retirecompte", &a.id, "nu pt", ""))
            }).collect();
            let consoles: Vec<Html> = all.list.iter().map(|x| {
                let who: Vec<&str> = x.accounts.iter().map(|a| a.name.as_str()).collect();
                let line = if who.is_empty() { tx("games.accounts.notPairedYet").to_string() } else { txv("games.accounts.paired", &[("c", &who.join(", "))]) };
                html!("<li>{}<div><b>{}</b><small>{} · {}</small><small>{}</small></div>{}</li>", little(true, ""), x.name, x.model(), x.power.text(), line, when(!x.paired(), || btv(tx("games.common.pair"), "associercelle", &x.id, "pt pr", "")))
            }).collect();
            html!(
                "<div class=\"g-cp\" {}><header><h2>{}</h2><button class=\"sf-x\" data-a=\"sfFerme\" aria-label=\"{}\">{}</button></header><section><h3>{}</h3><ul>{}</ul>{}</section><section><h3>{}</h3><ul>{}</ul>{}{}</section><section class=\"g-pass\"><div><h3>{}</h3><p>{}</p></div>{}{}</section></div>",
                enter(".g-cp>*"), tx("games.accounts.playstation"), tx("games.common.close"), picto("non"), tx("games.accounts.playstationNetworkAccounts"), accounts, bt(tx("games.pairing.addAnAccount"), "ajoutcompte", "pt", "plus"),
                tx("games.accounts.consolesOnThisNetwork"), consoles,
                when(all.list.is_empty(), || html!("<p class=\"d2\">{}</p>", tr("Aucune console pour l'instant. Laissez-la allumée ou en veille, sur le même réseau.", "No console yet. Keep it on or in rest mode, on the same network."))),
                when(all.address, || bt(tx("link.start.add.enterAnAddress"), "adresse", "pt", "plus")),
                tx("games.accounts.yourOtherDevices"), tx("games.accounts.accountsAndPairedConsolesTravel"), when(desk || all.send, || bt(tx("games.accounts.sendToADevice"), "envoyer", "", "envoi")), bt(tx("games.accounts.receiveFromAnotherDevice"), "recevoir", "", "telecharger")
            )
        }
        Sheet::Rename => one(html!("<h2>{}</h2>{}<div class=\"sf-bts\">{}{}</div>", tx("games.accounts.rename"), field("nom", tx("games.pairing.name"), &e.name, "", "", None), main_bt(tx("games.common.continue"), "renommeok", e.name.trim().is_empty()), back("liste"))),
        Sheet::Remove => {
            let k = all.accounts.iter().find(|a| a.id == e.renamed).map_or(0, |a| a.consoles);
            let q = match k { 0 => tr("Retirer le compte {c} ?", "Remove the account {c}?"), 1 => tr("Retirer le compte {c} et sa console ?", "Remove the account {c} and its console?"), _ => tr("Retirer le compte {c} et ses {n} consoles ?", "Remove the account {c} and its {n} consoles?") };
            one(html!("<h2>{}</h2><div class=\"sf-bts\">{}{}</div>", crate::textes::fill(q, &[("c", &e.name), ("n", &k.to_string())]), bt(tx("games.accounts.remove"), "retirecompteok", "g-er", ""), bt(tx("games.common.cancel"), "liste", "", "")))
        }
        Sheet::Send => {
            let what = txv("games.send.goTogetherEncryptedOverYour", &[("x", &count(all.accounts.len(), all.list.len()))]);
            let l: Vec<Html> = all.devices.iter().map(|d| choice("versa", &d.id, if d.tv { "tv" } else { "laptop" }, &d.name, true)).collect();
            one(html!("<h2>{}</h2><p>{}</p><h3>{}</h3>{}<p class=\"d2 g-aide\">{}</p><div class=\"sf-bts\">{}</div>", tx("games.send.sendToADevice"), what, tx("games.send.devicesWaiting"), if l.is_empty() { html!("<p>{}</p>", tx("games.send.noDeviceWaiting")) } else { html!("<div class=\"g-qui\">{}</div>", l) }, tx("games.send.onTheTvOrThe"), back("liste")))
        }
        Sheet::SendCode => {
            let bad = e.snag.map(|s| who(if s == Snag::Silent { "games.send.isntAnsweringAnyMore" } else { "games.send.codeRefusedCheckItOn" }));
            one(html!("<h2>{}</h2>{}<p class=\"{}\" role=\"status\">{}</p><div class=\"sf-bts\">{}{}</div>", who("games.send.enterTheCodeShownOn"), field("code6", tx("games.send.n6DigitCode"), &halves(&e.code, 3), if bad.is_some() { "g-code faux" } else { "g-code" }, "000 000", None), if bad.is_some() { "p-err" } else { "d2" }, bad, main_bt(tx("games.send.send"), "envoieok", digits(&e.code).len() < 6 || e.busy), back("envoyer")))
        }
        Sheet::Sent => one(html!("<h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}</div>", who("games.send.accountsAndConsolesSentTo"), tx("games.send.nothingToRedoThereThe"), close("pr"))),
        Sheet::Received => one(html!("<h2>{}</h2><p>{}</p><div class=\"sf-bts\">{}{}</div>", txv("games.receive.receivedAccountsConsoles", &[("comptes", &e.got.0.to_string()), ("consoles", &e.got.1.to_string())]), when(!e.ready.is_empty(), || html!("{}", txv("games.receive.isReadyYouCanPlay", &[("n", &e.ready)]))), when(!e.ready.is_empty(), || main_bt(tx("games.common.play"), "jouer", false)), close(""))),
        _ => {
            let leave = if e.alone || !desk { close("") } else { back("liste") };
            let (a, b) = halves(&e.shown, 3).split_once(' ').map_or((String::new(), String::new()), |(a, b)| (a.into(), b.into()));
            let left = tx("games.receive.validForAnother");
            let (l0, l1) = left.split_once("{t}").unwrap_or((left, ""));
            let code = if e.left.is_empty() {
                html!("<p class=\"p-err\" role=\"alert\">{}</p><p>{}</p><div class=\"sf-bts\">{}{}</div>", tx("games.receive.codeExpired"), tx("games.receive.onYourComputerOrPhone"), main_bt(tx("games.receive.newCode"), "recevoir", false), leave)
            } else {
                html!("<p class=\"g-gros\"><span>{}</span><span>{}</span></p><p>{}</p><p class=\"d2\" role=\"timer\">{}<span class=\"mono g-tps\">{}</span>{}</p><div class=\"sf-bts\">{}</div>", a, b, tx("games.receive.onYourComputerOrPhone"), l0, e.left, l1, leave)
            };
            html!("<div class=\"g-cp g-1 g-re\" {}><h2>{}</h2>{}</div>", enter(".g-cp>*"), tx("games.receive.receiveFromAnotherDevice"), code)
        }
    };
    Layer { class: "g-sf g-cps".into(), veil: true, body }
}

/// « Compte de la partie » : le menu sous le nom du compte.
pub fn accounts_menu(c: &Console) -> Layer {
    let l: Vec<Html> = c.accounts.iter().enumerate().map(|(i, a)| html!("<button role=\"menuitemradio\" aria-checked=\"{}\" class=\"sf-li\" data-a=\"compte\" data-v=\"{}\">{}<span>{}</span></button>", i == c.account, i, picto(if i == c.account { "ok" } else { "accounts" }), a.name)).collect();
    Layer { class: "menu g-quel".into(), veil: false, body: html!("{}<button role=\"menuitem\" class=\"sf-li\" data-a=\"associer\">{}<span>{}</span></button>", l, picto("plus"), tx("games.settings.pairWithAnotherAccount")) }
}

/// L'intérieur de la page d'une console.
pub fn frame(mode: &str, inner: Html) -> Html {
    html!("<div class=\"l-ui g-ui\" data-mode=\"{}\">{}</div>", mode, inner)
}

/// La page autour : la stèle derrière, sauf dans les réglages ; `open` : elle s'ouvre, l'interface s'efface.
pub fn stage(place: Place, dark: bool, margin: (f32, f32), mode: &str, open: bool, body: Html) -> Html {
    let tv = place != Place::Desk;
    html!(
        "<html class=\"{}\"><body><section class=\"scene on\" data-scene=\"console\"><div class=\"ecran {} {}\" data-teinte=\"{}\" style=\"--dx:{}px;--dy:{}px\"><div class=\"g-stele {}\"></div><div class=\"rideau\"></div>{}</div></section></body></html>",
        super::shell(dark || tv), if tv { "nuit g-tele" } else { "" }, if mode == "reglages" { "g-enreg" } else { "" }, Tint::Rubis.name(), margin.0, margin.1, if open { "ouvre" } else { "" }, body
    )
}

/// Un retour en haut des réglages.
pub fn back_bt() -> Html {
    html!("<button class=\"bt nu pt\" data-a=\"accueil\">{}<span>{}</span></button>", picto_c("retour", ""), tx("games.common.back"))
}
