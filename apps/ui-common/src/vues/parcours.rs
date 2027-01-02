//! Les parcours : bienvenue, ajouter un ordinateur, rejoindre avec un code, compte et relais, connexion qui dure, échecs
//! et fins de session. Une seule mise en page ; chaque vue dit ses textes, ses commandes et l'état du bloc. Le bloc raconte
//! l'avancement : éteint et sans image tant que l'ordinateur est inconnu, il prend sa dernière image dès qu'il est connu.

use super::accueil::{Computer, Steps, computer_steps, steps};
use super::{dispo, window_bar};
use super::{Place, bt, picto, picto_c, petit, voyant, when};
use crate::cristal::Html;
use crate::html;
use crate::i18n::tr;
use crate::textes::{list, tx, txv};

/// Chaque vue, sous le nom que lui donnent les maquettes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum View {
    /// Bienvenue, en trois écrans.
    B1,
    B2,
    B3,
    /// Aucun ordinateur ; un ordinateur tout près.
    #[default]
    V0,
    V1,
    /// Ajouter : la liste, le code, le refus, le lien, l'adresse, l'empreinte, ce n'est pas lui, l'identifiant, ajouté.
    A1,
    A2,
    A3,
    A4,
    A5,
    A6,
    A7,
    A8,
    A9,
    /// Le mot de passe a changé ; la Station a été réinstallée.
    P1,
    P2,
    /// La connexion, au milieu d'un parcours.
    C1,
    /// Ne répond pas, en veille, pas d'image, accès retiré, accès de loin coupé, autre réseau, pas de réseau.
    X1,
    X2,
    X3,
    X4,
    X5,
    X6,
    X7,
    /// Rejoindre : le code, l'attente, refusé, sans réponse.
    J1,
    J2,
    J3,
    J4,
    /// Fins : partage arrêté, retiré du partage, autre appareil, session arrêtée.
    F1,
    F2,
    F3,
    F4,
    /// Compte : la page ou le code, refusé, connecté ; un autre relais ; la demande d'accès ; gérer.
    K1,
    K2,
    K3,
    R1,
    D1,
    D2,
    D3,
    D4,
    G1,
    /// Un échec que l'app raconte ([`Form::told`]).
    E1,
}

impl View {
    pub fn name(self) -> String {
        format!("{self:?}").to_lowercase()
    }
}

/// Ce qui se lit et se tape dans un parcours.
#[derive(Clone, Debug, Default)]
pub struct Form {
    /// Une console PlayStation peut s'ajouter d'ici.
    pub consoles: bool,
    /// Un ordinateur s'ajoute aussi avec le compte donné par un ami.
    pub friends: bool,
    /// L'ordinateur dont on parle.
    pub name: String,
    /// Il est loin : la personne qui lit ses quatre groupes (vide : on ne sait pas son prénom).
    pub ask: Option<String>,
    pub detail: bool,
    pub reveal: bool,
    pub user: String,
    pub password: String,
    pub wrong: bool,
    pub address: String,
    pub link: String,
    pub error: String,
    pub searching: bool,
    pub code: String,
    pub quality: usize,
    pub first_name: String,
    pub relay: String,
    /// Le relais du compte (« share.kybernow.app »).
    pub account_relay: String,
    pub relay_state: RelayState,
    /// Les ordinateurs du réseau, puis ceux déjà ajoutés.
    pub found: Vec<Computer>,
    pub known: Vec<Computer>,
    /// La demande n'a pas été refusée : personne n'a répondu à temps.
    pub expired: bool,
    /// Le code d'appairage, celui du compte, celui de l'accès au relais.
    pub pair_code: String,
    pub account_code: String,
    pub access_code: String,
    /// Les empreintes, par groupes de quatre : maintenant, avant.
    pub now: Vec<String>,
    pub before: Vec<String>,
    /// « 1:58 »
    pub left: String,
    pub owner: String,
    pub told: Option<Told>,
    /// D'autres sessions continuent : fermer ne ramène pas à l'accueil.
    pub others: bool,
    /// L'appareil qui a pris la main.
    pub other: String,
    /// La phrase du cœur, à la place de celle de la maquette.
    pub said: Option<String>,
    pub steps: Steps,
    /// Le dessin d'un QR code (`<path>` seul) et son côté en modules.
    pub qr: Option<(String, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RelayState {
    #[default]
    None,
    Checking,
    Ok,
    NoAccounts,
    Private,
    Silent,
}

/// Le bloc derrière une vue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    pub life: f64,
    /// La dernière image derrière lui.
    pub picture: bool,
    pub beam: f64,
    pub open: f64,
    pub size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Size {
    /// À côté du texte.
    #[default]
    Big,
    Small,
    None,
}

/// Une fin ou un échec dits par l'app elle-même ([`View::E1`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Told {
    pub title: String,
    pub lead: String,
    pub acts: Vec<super::accueil::Command>,
    pub journal: bool,
}

/// Une vue, prête à montrer.
pub struct Page {
    view: View,
    back: Option<&'static str>,
    who: Option<(String, bool)>,
    title: String,
    lead: String,
    body: Option<Html>,
    acts: Vec<Html>,
    after: Option<Html>,
    foot: Option<(String, Option<&'static str>)>,
    class: &'static str,
    qr: u8,
    welcome: Option<usize>,
    pub scene: Scene,
}

const DARK: Scene = Scene { life: 0.0, picture: false, beam: 0.0, open: 0.0, size: Size::Big };
const HAZE: Scene = Scene { life: 0.42, picture: true, ..DARK };
const LIT: Scene = Scene { life: 1.0, picture: true, ..DARK };

#[derive(Clone, Copy)]
struct Kit {
    tv: bool,
}

#[derive(Clone, Copy, Default)]
struct Opt {
    main: bool,
    bare: bool,
    off: bool,
    value: &'static str,
    icon: &'static str,
    class: &'static str,
}
const MAIN: Opt = Opt { main: true, bare: false, off: false, value: "", icon: "", class: "" };
const BARE: Opt = Opt { main: false, bare: true, off: false, value: "", icon: "", class: "" };
const PLAIN: Opt = Opt { main: false, bare: false, off: false, value: "", icon: "", class: "" };

impl Kit {
    /// Une commande, à la taille de l'appareil.
    fn b(self, text: &str, act: &str, o: Opt) -> Html {
        let off = if o.off { Html("disabled=\"\"".into()) } else { Html::default() };
        let icon = when(!o.icon.is_empty(), || picto(o.icon));
        if self.tv {
            return html!("<button class=\"t-it {} {}\" data-a=\"{}\" data-v=\"{}\" {}>{}{}</button>", if o.main { "pr" } else if o.bare { "ac" } else { "" }, o.class, act, o.value, off, icon, text);
        }
        html!("<button class=\"bt {} {}\" data-a=\"{}\" data-v=\"{}\" {}>{}<span>{}</span></button>", if o.main { "pr gr" } else if o.bare { "nu" } else { "gr" }, o.class, act, o.value, off, icon, text)
    }
    fn field(self, id: &str, label: &str, value: &str, o: Field) -> Html {
        html!(
            "<label class=\"q-ch {}\"><span>{}</span><span class=\"q-in\"><input data-nom=\"{}\" data-ch=\"{}\" data-a=\"champ\" data-v=\"{}\" type=\"{}\" data-valeur=\"{}\" class=\"{}\" placeholder=\"{}\">{}</span><small role=\"status\">{}</small></label>",
            if o.error.is_empty() { "" } else { "faux" },
            label,
            label,
            id,
            id,
            if o.secret { "password" } else { "text" },
            if o.secret { "•".repeat(value.chars().count()) } else { value.to_string() },
            if o.mono { "mono" } else { "" },
            o.hint,
            when(o.eye, || html!("<button class=\"q-voir\" data-a=\"voir\">{}</button>", if o.secret { tx("link.start.common.show") } else { tx("link.start.common.hide") })),
            if o.error.is_empty() { html!("{}", o.help) } else { html!("<span class=\"p-err\">{}</span>", o.error) }
        )
    }
}

#[derive(Default)]
struct Field<'a> {
    secret: bool,
    eye: bool,
    mono: bool,
    hint: &'a str,
    help: &'a str,
    error: &'a str,
}

fn row(icon: Html, title: &str, text: Html, act: &str, value: &str, class: &str, off: bool, end: Html) -> Html {
    html!("<button class=\"q-li {}\" data-a=\"{}\" data-v=\"{}\" {}>{}<span><b>{}</b>{}</span>{}</button>", class, act, value, if off { Html("disabled=\"\"".into()) } else { Html::default() }, icon, title, when(!text.is_empty(), || html!("<small>{}</small>", text)), end)
}
fn way(icon: &str, title: &str, text: &str, act: &str) -> Html {
    row(picto(icon), title, html!("{}", text), act, "", "", false, picto_c("suite", "q-su"))
}
/// « On attend » : le voyant, ce que l'on attend, et une précision.
fn waiting(title: &str, text: &str) -> Html {
    html!("<p class=\"q-att\">{}<span><b>{}</b>{}</span></p>", voyant("veille"), title, when(!text.is_empty(), || html!("<small>{}</small>", text)))
}
fn groups(l: &[String], class: &str) -> Html {
    let g: Vec<Html> = l.iter().map(|x| html!("<i>{}</i>", x)).collect();
    html!("<span class=\"q-emp {}\">{}</span>", class, g)
}
fn checks(l: &[&str]) -> Html {
    let g: Vec<Html> = l.iter().map(|x| html!("<li>{}</li>", x)).collect();
    html!("<div class=\"q-ver\"><b>{}</b><ul>{}</ul></div>", tx("link.start.failed.thingsToCheck"), g)
}
/// Un code, lettre par lettre ; une espace ou un tiret sépare.
pub fn tiles(code: &str) -> Html {
    let l: Vec<Html> = code.chars().map(|c| if c.is_whitespace() || c == '-' { Html("<i class=\"esp\"></i>".into()) } else { html!("<i>{}</i>", c.to_string()) }).collect();
    html!("<span class=\"code\">{}</span>", l)
}
/// Le code d'un ajout : six cases vides le temps de le calculer.
pub fn pair_tiles(code: &str) -> Html {
    if !code.is_empty() { return tiles(code) }
    let three = || Html("<i></i><i></i><i></i>".into());
    html!("<span class=\"code\">{}<i class=\"esp\"></i>{}</span>", three(), three())
}
fn long_code(label: &str, code: &str) -> Html {
    html!("<div class=\"q-code q-long\"><small>{}</small>{}</div>", label, tiles(code))
}
pub fn qr(path: &str, n: u32) -> Html {
    html!("<svg class=\"qr\" viewBox=\"-2 -2 {} {}\"><path fill=\"#05070A\" d=\"{}\"></path></svg>", n + 4, n + 4, path)
}
fn qr_box(f: &Form) -> Html {
    html!("<div class=\"q-qr\">{}</div>", f.qr.as_ref().map(|(p, n)| qr(p, *n)))
}

/// Les ordinateurs du réseau, puis ceux que l'on a déjà.
fn nearby(f: &Form, known: bool) -> Html {
    if f.searching && f.found.is_empty() {
        return waiting(tx("link.start.add.searchingThisNetwork"), "");
    }
    let mut l: Vec<Html> = f.found.iter().enumerate().map(|(i, c)| {
        // Le bouton vise l'ordinateur lu, pas son rang : la liste change pendant qu'on vise.
        let rank = i.to_string();
        let os = if c.os.is_empty() { String::new() } else { format!("{} · ", c.os) };
        row(petit(c.tint, false), &c.name, html!("{}{}{}", voyant("veille"), os, tx("link.start.add.onThisNetwork")), "choisir", if c.id.is_empty() { &rank } else { &c.id }, "fort", false, html!("<em>{}</em>", tx("link.start.add.add")))
    }).collect();
    if known {
        l.extend(f.known.iter().map(|c| {
            let v = html!("<span class=\"vg {}\">{}{}</span>", if c.state.dark() { "off" } else { "" }, c.picture.as_ref().map(|p| html!("<img src=\"{}\"></img>", p)), petit(c.tint, !c.state.dark()));
            row(v, &c.name, html!("{}{}", voyant(if c.state.dark() { "eteint" } else { "" }), c.os), "", "", "", true, html!("<em class=\"d2\">{}</em>", tx("link.start.add.alreadyAdded")))
        }));
    }
    html!("<div class=\"q-lis\" role=\"group\">{}</div>", l)
}

/// Une vue. `alone` : aucun ordinateur connu, la liste ne montre pas « Déjà ajouté ».
pub fn page(v: View, f: &Form, place: Place) -> Page {
    let k = Kit { tv: place != Place::Desk };
    let tv = k.tv;
    let n = f.name.as_str();
    let mut p = Page { view: v, back: None, who: None, title: String::new(), lead: String::new(), body: None, acts: Vec::new(), after: None, foot: None, class: "", qr: 0, welcome: None, scene: DARK };
    let home = || k.b(tx(if f.others { "link.start.common.close" } else { "link.start.common.backToHome" }), "accueil", PLAIN);
    let to = |value| Opt { value, ..PLAIN };
    let main_to = |value| Opt { value, ..MAIN };
    let password = |label: &str| {
        let shown = f.reveal;
        k.field("p", label, &f.password, Field { secret: !shown, eye: true, error: if f.wrong { tx("link.start.credentials.passwordRefusedCheckTheCapital") } else { "" }, help: tx("link.start.credentials.thisDeviceKeepsItIn"), ..Field::default() })
    };
    match v {
        View::B1 => {
            (p.welcome, p.class) = (Some(0), "q-un");
            p.scene = Scene { open: 0.105, beam: 1.0, ..LIT };
            (p.title, p.lead) = (tx("link.start.welcomeScreen1.yourComputerOnAllYour").into(), tx("link.start.welcomeScreen1.playWorkAndGetBack").into());
            p.acts = vec![k.b(tx("link.start.common.continue"), "va", main_to("b2"))];
        }
        View::B2 => {
            p.welcome = Some(1);
            p.scene = Scene { size: Size::Small, ..LIT };
            p.title = tx("link.start.welcomeScreen2.withAnAccountEverythingFollows").into();
            if !tv { p.lead = tx("link.start.welcomeScreen2.yourComputersAreWaitingWherever").into() }
            let l: Vec<Html> = [("route", tx("link.start.welcomeScreen2.awayFromHome"), tx("link.start.welcomeScreen2.reachYourComputerFromAnywhere")), ("devices", tx("link.start.welcomeScreen2.allYourDevices"), tx("link.start.welcomeScreen2.yourComputersShowUpOn")), ("guests", tx("link.start.welcomeScreen2.shareAndLend"), tx("link.start.welcomeScreen2.inviteAFriendToPlay")), ("reglages", tx("link.start.welcomeScreen2.yourSettings"), tx("link.start.welcomeScreen2.profileFormatAndBitrateFollow"))].iter().map(|(i, a, b)| html!("<li>{}<div><b>{}</b><p>{}</p></div></li>", picto(i), a, b)).collect();
            p.body = Some(html!("<ul class=\"q-av\">{}</ul>", l));
            p.acts = if tv { vec![k.b(tx("link.start.account.continueWithoutAnAccount"), "va", to("b3"))] } else { vec![k.b(tx("link.start.account.connectAnAccount"), "compte", MAIN), k.b(tx("link.start.account.createAnAccount"), "creer", PLAIN), k.b(tx("link.start.account.continueWithoutAnAccount"), "va", Opt { value: "b3", ..BARE })] };
            if tv { p.qr = 2 } else { p.foot = Some((txv("link.start.welcomeScreen2.youTypeYourPasswordOn", &[("relais", &f.account_relay)]), None)) }
        }
        View::B3 => {
            p.welcome = Some(2);
            (p.title, p.lead) = (tx("link.start.welcomeScreen3.addYourComputer").into(), tx("link.start.welcomeScreen3.kybernowStationGoesOnThe").into());
            p.body = Some(html!("{}<div class=\"q-opts un\">{}{}</div>", nearby(f, false), way("code", tx("link.start.welcomeScreen3.didAFriendGiveYou"), tx("link.start.welcomeScreen3.enterItToOpenTheir"), "joindre"), row(picto("telecharger"), tx("link.start.welcomeScreen3.stationNotInstalledYet"), html!("{}", tx("link.start.welcomeScreen3.wwwKybernowAppEnDownload")), "station", "", "", false, picto_c("biais", "q-su"))));
        }
        View::V0 => {
            (p.title, p.lead) = (tx("link.start.emptyHome.findYourComputers").into(), tx("link.start.emptyHome.withAKybernowAccountYour").into());
            p.acts = vec![k.b(tx("link.start.account.connectAnAccount"), "compte", MAIN)];
            if !tv { p.acts.push(k.b(tx("link.start.account.createAnAccount"), "creer", PLAIN)) }
            p.after = Some(html!("<div class=\"q-ou\"><p>{}</p><div class=\"q-opts\">{}{}</div></div>", tx("link.start.emptyHome.orWithoutAnAccount"), row(picto("plus"), tx("link.start.emptyHome.addAComputer"), html!("{}{}", voyant("veille"), tx("link.start.emptyHome.searchingThisNetwork")), "ajout", "", "", false, picto_c("suite", "q-su")), way("code", tx("link.start.emptyHome.joinWithACode"), tx("link.start.add.someoneIsSharingOrLending"), "joindre")));
        }
        View::V1 => {
            p.scene = Scene { life: 0.12, beam: 0.5, ..DARK };
            (p.title, p.lead) = (txv("link.start.emptyHome.isNearby", &[("n", n)]), tx("link.start.emptyHome.kybernowStationIsInstalledOn").into());
            p.acts = vec![k.b(&txv("link.start.emptyHome.add", &[("n", n)]), "choisir", main_to("0")), k.b(tx("link.start.emptyHome.joinWithACode"), "joindre", PLAIN)];
            p.after = Some(html!("<div class=\"q-ou\"><div class=\"q-opts un\">{}</div></div>", way("accounts", tx("link.start.account.connectAnAccount"), tx("link.start.add.yourComputersArriveByThemselves"), "compte")));
        }
        View::A1 => {
            (p.back, p.scene.size) = (Some("accueil"), Size::Small);
            p.title = tx("link.start.add.addAComputer").into();
            let ways: &[(&str, &str, &str, &str)] = &[("biais", tx("link.start.add.pasteALink"), tx("link.start.add.theOneInAdminOn"), "lien"), ("network", tx("link.start.add.enterAnAddress"), tx("link.start.add.throughAVpnOrAnother"), "adresse"), ("accounts", tx("link.start.add.connectAnAccount"), tx("link.start.add.yourComputersArriveByThemselves"), "compte"), ("code", tx("link.start.add.joinWithACode"), tx("link.start.add.someoneIsSharingOrLending"), "joindre")];
            let mut l: Vec<Html> = ways.iter().skip(tv as usize).map(|(i, a, b, act)| way(i, a, b, act)).collect();
            if f.friends { l.push(way("lend", tx("settings.lend.withAFriendAccount"), tr("Celui que votre ami vous a donné, sur son réseau", "The one your friend gave you, on their network"), "ami")) }
            // La télé n'a pas de pied de page : la console est une ligne de plus.
            if tv && f.consoles { l.push(way("pad", tx("link.start.add.addAPlaystationConsole"), "", "console")) }
            p.body = Some(html!("{}<h2 class=\"q-h2\">{}</h2><div class=\"q-opts\">{}</div>", nearby(f, true), tx("link.start.add.notInTheList"), l));
            p.foot = Some((tx("link.start.add.addAPlaystationConsole").into(), Some("console")));
        }
        View::A2 => {
            (p.back, p.scene.beam) = (Some("a1"), 0.35);
            (p.title, p.lead) = (tx("link.start.compareCode.compareThisCode").into(), txv("link.start.compareCode.aRequestIsShowingOn", &[("n", n)]));
            p.body = Some(html!("<div class=\"q-code\"><small>{}</small>{}</div>{}", tx("link.start.compareCode.thisDevicesCode"), pair_tiles(&f.pair_code), if f.searching { waiting(tx("link.start.address.lookingForTheComputer"), "") } else { waiting(&txv("link.start.compareCode.waitingForYouToAccept", &[("n", n)]), tx("link.start.compareCode.youOnlyDoThisOnce")) }));
            if f.searching { p.lead = String::new() }
            p.acts = vec![k.b(tx("link.start.common.cancel"), "va", to("a1"))];
            if dispo::has(dispo::Fonction::SansEtreDevant) { p.acts.push(k.b(tx("link.start.compareCode.imNotAtTheComputer"), "va", Opt { value: "a6", off: f.searching, ..BARE })) }
        }
        View::A3 => {
            p.back = Some("a1");
            let said = if f.expired { (tr("La demande a expiré", "The request has expired").into(), tr("Personne ne l’a acceptée à temps sur {n}.", "Nobody accepted it in time on {n}.").replace("{n}", n)) } else { (txv("link.start.compareCode.theRequestWasDeclinedOn", &[("n", n)]), tx("link.start.compareCode.ifThatWasAMistake").into()) };
            (p.title, p.lead) = said;
            p.acts = vec![k.b(tx("link.start.compareCode.askForANewCode"), "va", main_to("a2")), k.b(tx("link.start.wrongComputer.backToTheList"), "va", to("a1"))];
        }
        View::A4 => {
            p.back = Some("a1");
            (p.title, p.lead) = (tx("link.start.scan.pasteTheLink").into(), tx("link.start.scan.onTheComputerOpenAdmin").into());
            p.body = Some(k.field("lien", tx("link.start.scan.adminLink"), &f.link, Field { mono: true, hint: "kybernow://", error: &f.error, ..Field::default() }));
            p.acts = vec![k.b(tx("link.start.common.continue"), "lienok", Opt { off: f.link.is_empty(), ..MAIN })];
            if !tv { p.acts.push(k.b(tx("link.start.scan.paste"), "coller", PLAIN)) }
        }
        View::A5 => {
            p.back = Some("a1");
            (p.title, p.lead) = (tx("link.start.address.enterTheComputersAddress").into(), tx("link.start.address.itsShownInAdminOn").into());
            p.body = Some(html!("{}{}", k.field("adr", tx("link.start.address.address"), &f.address, Field { mono: true, hint: "192.168.1.24", error: &f.error, ..Field::default() }), when(f.searching, || waiting(tx("link.start.address.lookingForTheComputer"), ""))));
            p.acts = vec![k.b(tx("link.start.address.continue"), "adrok", Opt { off: f.address.is_empty() || f.searching, ..MAIN })];
        }
        View::A6 => {
            // Jamais l'empreinte reçue dans la vignette : les deux côtés seraient toujours identiques.
            let hidden = vec!["••••".to_string(); f.now.len()];
            (p.back, p.scene.beam) = (Some("a1"), 0.35);
            (p.title, p.lead) = (txv("link.start.checkComputer.isThisReally", &[("n", n)]), match f.ask.as_deref() {
                None => tx("link.start.checkComputer.lookAtAdminOnThe").into(),
                Some("") => tx("link.start.checkComputer.askThePersonWhoInvited").into(),
                Some(who) => txv("link.start.checkComputer.askToReadYouThese", &[("n", who)]),
            });
            p.body = Some(html!("<div class=\"q-comp\"><div><small>{}</small>{}{}</div><div class=\"la\"><small>{}</small><div class=\"q-mini\"><span></span><p><i></i><i></i><i></i></p>{}</div></div></div>", tx("link.start.checkComputer.onThisDevice"), groups(&f.now, ""), when(!tv, || html!("<small class=\"q-vois\">{}</small>", tr("Comparez avec ce qu’affiche Admin", "Compare with what Admin shows"))), tx("link.start.checkComputer.inAdmin"), groups(&hidden, "mi")));
            p.acts = vec![k.b(tx("link.start.checkComputer.theyMatch"), "va", main_to("a8")), k.b(tx("link.start.checkComputer.theyreDifferent"), "va", to("a7"))];
            p.foot = Some((tx("link.start.checkComputer.adminCallsThemTheFingerprint").into(), None));
        }
        View::A7 => {
            p.back = Some("a1");
            (p.title, p.lead) = (tx("link.start.wrongComputer.dontGoAnyFurther").into(), tx("link.start.wrongComputer.thisIsntTheComputerYou").into());
            p.acts = vec![k.b(tx("link.start.wrongComputer.backToTheList"), "va", main_to("a1"))];
        }
        View::A8 => {
            (p.back, p.scene.beam) = (Some("a1"), 0.7);
            (p.title, p.lead) = (txv("link.start.credentials.yourAccessTo", &[("n", n)]), tx("link.start.credentials.theUsernameAndPasswordChosen").into());
            p.body = Some(html!("<div class=\"q-form\">{}{}</div>", k.field("u", tx("link.start.credentials.username"), &f.user, Field::default()), password(tx("link.start.credentials.password"))));
            p.acts = vec![k.b(tx("link.start.credentials.addTheComputer"), "accesok", Opt { off: f.user.is_empty() || f.password.is_empty() || f.searching, ..MAIN })];
        }
        View::A9 => {
            (p.back, p.scene) = (Some("accueil"), LIT);
            (p.title, p.lead) = (txv("link.start.added.hasBeenAdded", &[("n", n)]), tx("link.start.added.hereIsItsLatestPicture").into());
            p.acts = vec![k.b(tx("link.start.common.connect"), "relier", MAIN), home()];
            p.after = Some(html!("<div class=\"q-ou\"><div class=\"q-opts un\">{}</div></div>", way("accounts", tx("link.start.account.connectAnAccount"), tx("link.start.accountHint.findItAwayFromHomeAnd"), "compte")));
        }
        View::P1 => {
            (p.back, p.scene, p.who) = (Some("accueil"), HAZE, Some((n.into(), true)));
            (p.title, p.lead) = (tx("link.start.passwordChanged.thePasswordHasChanged").into(), txv("link.start.passwordChanged.noLongerAcceptsTheOne", &[("n", n)]));
            p.body = Some(html!("<div class=\"q-form un\">{}</div>", password(tx("link.start.passwordChanged.newPassword"))));
            p.acts = vec![k.b(tx("link.start.common.connect"), "mdpok", Opt { off: f.password.is_empty(), ..MAIN }), k.b(tx("link.start.passwordChanged.askForAccessWithA"), "redemande", PLAIN)];
        }
        View::P2 => {
            (p.back, p.scene, p.who) = (Some("accueil"), HAZE, Some((n.into(), true)));
            (p.title, p.lead) = (txv("link.start.reinstalled.thisDeviceNoLongerRecognises", &[("n", n)]), tx("link.start.reinstalled.thatsNormalIfYouReinstalled").into());
            let both = html!("<dl {}><div><dt>{}</dt><dd>{}</dd></div><div><dt>{}</dt><dd>{}</dd></div></dl>", if f.detail { Html::default() } else { Html("hidden=\"\"".into()) }, tx("link.start.reinstalled.before"), groups(&f.before, "mi"), tx("link.start.reinstalled.now"), groups(&f.now, "mi"));
            p.body = Some(html!("<div class=\"q-det\"><button data-a=\"det\" aria-expanded=\"{}\">{}{}</button>{}</div>", f.detail, tx("link.start.reinstalled.compareBeforeAndNow"), picto("bas"), both));
            p.acts = vec![k.b(tx("link.start.reinstalled.iReinstalledIt"), "redemande", MAIN), k.b(tx("link.start.reinstalled.dontConnect"), "accueil", PLAIN)];
        }
        View::C1 => {
            p.scene = Scene { beam: f.steps.at as f64 / 3.0, ..LIT };
            p.title = n.into();
            p.body = Some(steps(&f.steps, &computer_steps()));
            p.acts = vec![k.b(tx("link.start.common.cancel"), "annuler", PLAIN)];
        }
        View::X1 | View::X2 | View::X3 | View::X4 | View::X5 | View::X6 | View::X7 => {
            (p.scene, p.who) = (HAZE, Some((n.into(), true)));
            let known = |key: &str| (tx(&format!("link.errors.{key}.title")).to_string(), tx(&format!("link.errors.{key}.text")).to_string());
            (p.title, p.lead) = match v {
                View::X1 => (known("silent").0, txv("link.start.noAnswer.hasntSentAnythingBackFor", &[("n", n)])),
                View::X2 => known("asleep"),
                View::X3 => (tx("link.start.noPicture.thePictureIsntComingThrough").into(), tx("link.start.noPicture.theStationRestartedButThat").into()),
                View::X4 => known("revoked"),
                View::X5 => known("remoteOff"),
                View::X6 => known("away"),
                _ => known("network"),
            };
            p.body = match v {
                View::X1 => Some(checks(&[tx("link.start.noAnswer.itsOnAndSignedIn"), tx("link.start.noAnswer.theStationIconIsNext"), tx("link.start.noAnswer.thisDeviceAndTheComputer")])),
                View::X3 => Some(checks(&[tx("link.start.noPicture.restartTheComputerIfYoure"), tx("link.start.noPicture.checkThatItsGraphicsDriver")])),
                _ => None,
            };
            p.acts = vec![match v {
                View::X2 => k.b(tx("link.start.asleep.wake"), "reveil", Opt { icon: "power", ..MAIN }),
                View::X4 => k.b(tx("link.start.passwordChanged.askForAccessWithA"), "redemande", MAIN),
                View::X5 => k.b(tx("link.start.common.backToHome"), "accueil", MAIN),
                View::X6 => k.b(tx("link.start.account.connectAnAccount"), "compte", MAIN),
                _ => k.b(tx("link.start.common.tryAgain"), "relier", MAIN),
            }];
            if v != View::X5 { p.acts.push(home()) }
            if matches!(v, View::X1 | View::X3) { p.foot = Some((tx("link.start.common.sendTheLog").into(), Some("journal"))) }
        }
        View::E1 => {
            let t = f.told.clone().unwrap_or_default();
            (p.scene, p.who) = (HAZE, Some((n.into(), true)));
            (p.title, p.lead) = (t.title, t.lead);
            p.acts = t.acts.iter().map(|c| k.b(&c.label, c.act, Opt { main: c.main, off: c.off, icon: c.icon, ..PLAIN })).collect();
            p.foot = t.journal.then(|| (tx("link.start.common.sendTheLog").into(), Some("journal")));
        }
        View::J1 => {
            (p.back, p.scene.size, p.class) = (Some("accueil"), if tv { Size::None } else { Size::Small }, "q-join");
            (p.title, p.lead) = (tx("link.start.join.joinWithACode").into(), tx("link.start.join.theCodeOfAShare").into());
            let typed: Vec<char> = f.code.chars().collect();
            let cells: Vec<Html> = (0..6).map(|i| html!("{}<i class=\"{}\">{}</i>", when(i == 3, || Html("<i class=\"esp\"></i>".into())), if i == typed.len() { "ici" } else { "" }, typed.get(i).map(|c| c.to_string()))).collect();
            let entry = html!("<div class=\"q-saisie {}\"><span class=\"code\">{}</span>{}</div>", if f.error.is_empty() { "" } else { "faux" }, cells, when(!tv, || html!("<input data-ch=\"code\" data-a=\"champ\" data-v=\"code\" data-valeur=\"\">")));
            let said = if f.searching { Some(html!("{} {}", voyant("veille"), tx("link.start.join.lookingForTheShare"))) } else { when(!f.error.is_empty(), || html!("<span class=\"p-err\">{}</span>", f.error)) };
            let pad = when(tv, || {
                let l: Vec<Html> = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "", "0", "<"].iter().map(|x| if x.is_empty() { Html("<span></span>".into()) } else { html!("<button class=\"t-it\" data-a=\"chiffre\" data-v=\"{}\">{}</button>", x, if *x == "<" { picto("retour") } else { html!("{}", x) }) }).collect();
                html!("<div class=\"q-pave\" role=\"group\">{}</div>", l)
            });
            let names = list("link.start.join.qualities");
            let quality = if tv {
                let l: Vec<Html> = names.iter().enumerate().map(|(i, x)| html!("<button class=\"t-it pf {}\" data-a=\"qual\" data-v=\"{}\">{}</button>", if i == f.quality { "actif" } else { "" }, i, x)).collect();
                html!("<div class=\"t-prof\">{}</div>", l)
            } else {
                super::choix(tx("link.start.join.pictureQuality"), &names, Some(f.quality), "qual", "")
            };
            p.body = Some(html!("<div class=\"q-jo\"><div class=\"q-jc\"><small class=\"q-lab\">{}</small>{}<p class=\"q-je\" role=\"status\">{}</p>{}</div><div class=\"q-jd\">{}<div class=\"q-jq\"><small class=\"q-lab\">{}</small>{}</div></div></div>", tx("link.start.join.sixDigitCode"), entry, said, pad, k.field("prenom", tx("link.start.join.yourName"), &f.first_name, Field { help: tx("link.start.join.thePersonSharingWillSee"), ..Field::default() }), tx("link.start.join.pictureQuality"), quality));
            p.acts = vec![k.b(tx("link.start.join.join"), "joinok", Opt { off: f.code.len() < 6 || f.searching, ..MAIN })];
        }
        View::J2 => {
            p.scene.beam = 0.5;
            (p.title, p.lead) = (tx("link.start.joinWaiting.yourRequestHasBeenSent").into(), txv("link.start.joinWaiting.thePersonSharingHasTo", &[("p", &f.first_name)]));
            p.body = Some(waiting(tx("link.start.deviceAccess.waitingForTheirApproval"), &txv("link.start.joinWaiting.withNoAnswerTheRequest", &[("s", &f.left)])));
            p.acts = vec![k.b(tx("link.start.common.cancel"), "va", to("j1"))];
        }
        View::J3 | View::J4 => {
            (p.title, p.lead) = if v == View::J3 { (tx("link.start.joinRefused.yourRequestWasDeclined").into(), tx("link.start.joinRefused.checkWithThePersonSharing").into()) } else { (tx("link.start.joinNoAnswer.nobodyAnswered").into(), tx("link.start.joinNoAnswer.thePersonSharingDidntSee").into()) };
            p.acts = vec![k.b(tx("link.start.join.askAgain"), "va", main_to("j2")), home()];
        }
        View::F1 | View::F2 => {
            (p.scene, p.who) = (HAZE, Some((n.into(), false)));
            (p.title, p.lead) = if v == View::F1 { (txv("link.start.shareStopped.stoppedSharing", &[("personne", &f.owner)]), tx("link.start.shareStopped.askThemForANew").into()) } else { (txv("link.start.removedFromShare.removedYouFromTheShare", &[("personne", &f.owner)]), tx("link.start.removedFromShare.theShareGoesOnWithout").into()) };
            p.acts = if v == View::F1 { vec![k.b(tx("link.start.join.joinWithACode"), "va", main_to("j1")), home()] } else { vec![k.b(tx("link.start.common.backToHome"), "accueil", MAIN)] };
        }
        View::F3 => {
            (p.scene, p.who) = (Scene { life: 0.75, ..HAZE }, Some((n.into(), false)));
            (p.title, p.lead) = (tx("link.start.takenOver.theSessionHasMoved").into(), txv("link.start.takenOver.tookOverNothingIsLost", &[("n", n), ("appareil", &f.other)]));
            p.acts = vec![k.b(tx("link.start.takenOver.takeBackControl"), "relier", MAIN), home()];
        }
        View::F4 => {
            (p.scene, p.who) = (HAZE, Some((n.into(), true)));
            (p.title, p.lead) = (tx("link.start.sessionStopped.theSessionStopped").into(), txv("link.start.sessionStopped.hasntAnsweredFor20Seconds", &[("n", n)]));
            p.acts = vec![k.b(tx("link.start.sessionStopped.resume"), "relier", MAIN), home()];
            p.foot = Some((tx("link.start.common.sendTheLog").into(), Some("journal")));
        }
        View::K1 if tv => {
            (p.qr, p.class, p.title) = (1, "q-cpt", tx("link.start.tvAccount.connectAKybernowAccount").into());
            p.body = Some(html!("<ol class=\"q-et\"><li>{}</li><li>{}{}</li><li>{}</li></ol><p class=\"q-sinon\">{}</p>{}", tx("link.start.tvAccount.scanTheQrCodeWith"), tx("link.start.tvAccount.checkThatThisCodeAlso"), tiles(&f.account_code), tx("link.start.tvAccount.tapConnect"), txv("link.start.tvAccount.withoutScanningOpenAndEnter", &[("a", &format!("{}/tv", f.account_relay))]), waiting(tx("link.start.tvAccount.waitingForYourPhone"), &txv("link.start.tvAccount.theCodeChangesInMin", &[("n", &f.left)]))));
            p.acts = vec![k.b(tx("link.start.account.continueWithoutAnAccount"), "accueil", BARE), k.b(&format!("{} · {}", txv("link.start.tvAccount.relay", &[("r", &f.account_relay)]), tx("link.start.tvAccount.anotherRelay")), "va", Opt { value: "r1", class: "q-rel", ..BARE })];
            p.foot = Some((tx("link.start.tvAccount.noAccountYetCreateIt").into(), None));
        }
        View::K1 => {
            p.scene.beam = 0.4;
            (p.title, p.lead) = (tx("link.start.account.signingIn").into(), tx("link.start.account.finishOnTheAccountPage").into());
            p.body = Some(waiting(&txv("link.start.account.kybernowAccount", &[("r", &f.account_relay)]), ""));
            p.acts = vec![k.b(tx("link.start.common.cancel"), "accueil", PLAIN), k.b(tx("link.start.tvAccount.anotherRelay"), "va", Opt { value: "r1", ..BARE })];
        }
        View::K2 => {
            (p.title, p.lead) = (tx("link.start.tvAccount.signInDeclinedOnThe").into(), tx("link.start.tvAccount.ifYouDidntMeanTo").into());
            p.acts = vec![k.b(tx("link.start.tvAccount.newCode"), "va", main_to("k1")), k.b(tx("link.start.account.continueWithoutAnAccount"), "accueil", PLAIN)];
        }
        View::K3 => {
            p.scene = LIT;
            (p.title, p.lead) = (txv("link.start.tvAccount.sAccountIsConnected", &[("personne", &f.owner)]), if tv { tx("link.start.tvAccount.yourComputersAreArrivingOn") } else { tx("link.start.tvAccount.yourComputersAreArrivingOnThis") }.into());
            let l: Vec<Html> = f.known.iter().map(|c| html!("<li><span class=\"vg {}\">{}{}</span><b>{}</b></li>", if c.state.dark() { "off" } else { "" }, c.picture.as_ref().map(|p| html!("<img src=\"{}\"></img>", p)), petit(c.tint, !c.state.dark()), c.name)).collect();
            p.body = Some(html!("<ul class=\"q-arr\">{}</ul>", l));
            p.acts = vec![k.b(tx("link.start.tvAccount.seeMyComputers"), "accueil", MAIN)];
        }
        View::R1 => {
            p.back = Some("k1");
            (p.title, p.lead) = (tx("link.start.relay.anotherRelay").into(), txv("link.start.relay.forAnAccountOpenedAt", &[("relais", &f.account_relay)]));
            let s = f.relay_state;
            let said = match s { RelayState::Ok => Some(("", tx("link.start.relay.relayReachedAccountsOn"))), RelayState::NoAccounts => Some(("alerte", tx("link.start.relay.relayReachedNoAccounts"))), RelayState::Private => Some(("alerte", tx("link.start.deviceAccess.thisRelayChoosesItsDevices"))), RelayState::Checking => Some(("veille", tx("link.start.relay.checking"))), _ => None };
            p.body = Some(html!("{}{}{}", k.field("rel", tx("link.start.relay.relayAddress"), &f.relay, Field { mono: true, hint: "relais.exemple.org:9443", error: if s == RelayState::Silent { tx("link.start.relay.theRelayIsntAnsweringCheck") } else { "" }, ..Field::default() }), said.map(|(d, t)| html!("<p class=\"q-rs\" role=\"status\">{}<b>{}</b></p>", voyant(d), t)), when(s == RelayState::NoAccounts, || html!("<p class=\"q-rx\">{}</p>", tx("link.start.relay.thisRelayHasNoKybernow")))));
            p.acts = vec![if s == RelayState::Private { k.b(tx("link.start.relay.requestAccess"), "va", main_to("d1")) } else { k.b(tx("link.start.relay.continue"), "relok", Opt { off: s != RelayState::Ok, ..MAIN }) }, k.b(&txv("link.start.relay.backTo", &[("relais", &f.account_relay)]), "relnon", BARE)];
        }
        View::D1 => {
            p.back = Some("r1");
            (p.title, p.lead) = (tx("link.start.deviceAccess.thisRelayChoosesItsDevices").into(), txv("link.start.deviceAccess.thePersonWhoManagesHas", &[("r", &f.relay)]));
            p.acts = vec![k.b(tx("link.start.relay.requestAccess"), "va", main_to("d2")), k.b(tx("link.start.common.cancel"), "va", to("r1"))];
        }
        View::D2 => {
            p.scene.beam = 0.5;
            (p.title, p.lead) = (tx("link.start.deviceAccess.requestSent").into(), tx("link.start.deviceAccess.giveThisCodeToThe").into());
            p.body = Some(html!("{}{}", long_code(tx("link.start.deviceAccess.thisDevicesCode"), &f.access_code), waiting(tx("link.start.deviceAccess.waitingForTheirApproval"), "")));
            p.acts = vec![k.b(tx("link.start.common.cancel"), "va", to("r1"))];
        }
        View::D3 => {
            p.scene = Scene { life: 0.5, beam: 1.0, ..DARK };
            (p.title, p.lead) = (tx("link.start.deviceAccess.accessGranted").into(), txv("link.start.deviceAccess.youCanNowConnectYour", &[("r", &f.relay)]));
            p.acts = vec![k.b(tx("link.start.account.connectAnAccount"), "relok", MAIN)];
        }
        View::D4 => {
            (p.title, p.lead) = (tx("link.start.deviceAccess.accessWasRefused").into(), txv("link.start.deviceAccess.thePersonWhoManagesDidnt", &[("r", &f.relay)]));
            p.body = Some(long_code(tx("link.start.deviceAccess.thisDevicesCode"), &f.access_code));
            p.acts = vec![k.b(tx("link.start.relay.requestAccess"), "va", main_to("d2")), k.b(tx("link.start.tvAccount.anotherRelay"), "va", to("r1"))];
        }
        View::G1 => {
            (p.qr, p.back) = (1, Some("accueil"));
            (p.title, p.lead) = (tx("link.start.manageAccount.manageYourAccount").into(), tx("link.start.manageAccount.scanThisQrCodeWith").into());
            p.body = Some(html!("<p class=\"q-qui\">{}<b>{}</b></p>", picto("accounts"), f.owner));
            p.acts = vec![k.b(tx("link.start.manageAccount.signOut"), "sortir", PLAIN), k.b(tx("link.start.common.close"), "accueil", BARE)];
        }
    }
    if let Some(t) = &f.said { p.lead.clone_from(t) }
    p
}

impl Page {
    /// L'intérieur de l'écran, à poser dans [`shell`].
    pub fn html(&self, f: &Form, place: Place) -> Html {
        let tv = place != Place::Desk;
        let back = self.back.map(|r| if tv {
            html!("<button class=\"t-ann q-ret\" data-a=\"va\" data-v=\"{}\" tabindex=\"-1\"><kbd>{}</kbd>{}</button>", r, picto("retour"), tx("link.start.common.back"))
        } else {
            html!("<button class=\"bt nu q-ret\" data-a=\"va\" data-v=\"{}\">{}<span>{}</span></button>", r, picto("retour"), tx("link.start.common.back"))
        });
        let welcome = self.welcome.map(|i| {
            let skip = if i == 2 { tx("link.start.common.later") } else { tx("link.start.welcome.skip") };
            let dots: Vec<Html> = (0..3).map(|j| html!("<li class=\"{}\"></li>", if j <= i { "la" } else { "" })).collect();
            html!("<div class=\"q-logo\">{}</div><div class=\"q-pas\">{}</div><ol class=\"q-fil\">{}</ol>", super::logo("link"), if tv { html!("<button class=\"t-it ac\" data-a=\"accueil\">{}</button>", skip) } else { bt(skip, "accueil", "nu", "") }, dots)
        });
        let foot = self.foot.as_ref().and_then(|(t, act)| match act {
            // Une télé a la même aide qu'un ordinateur quand une connexion échoue : son journal passe par un QR code.
            Some("journal") if tv => Some(html!("<button class=\"t-it ac q-jnl\" data-a=\"journal\">{}</button>", t)),
            Some(_) if tv => None,
            Some(a) => Some(html!("<button class=\"lien q-pied\" data-a=\"{}\"><span>{}</span></button>", a, t)),
            None => Some(html!("<p class=\"q-pied d2\">{}</p>", t)),
        });
        let side = match self.qr {
            0 => None,
            2 => Some(html!("<div class=\"q-qrc\"><b>{}</b>{}{}<small>{}/tv</small></div>", tx("link.start.account.connectAnAccount"), qr_box(f), tiles(&f.account_code), f.account_relay)),
            _ => Some(qr_box(f)),
        };
        html!(
            "<div class=\"q-ui {}\">{}{}{}<main class=\"q-col {} {} v-{}\">{}<h1>{}</h1>{}{}{}{}{}</main>{}</div>",
            if tv { "t-ui" } else { "l-ui" },
            when(!tv, window_bar),
            welcome,
            back,
            self.class,
            match self.scene.size { Size::None => "seul", Size::Small => "pet", Size::Big => "" },
            self.view.name(),
            self.who.as_ref().map(|(n, bad)| html!("<p class=\"q-qui2\">{}<b>{}</b></p>", voyant(if *bad { "alerte" } else { "eteint" }), n)),
            self.title,
            when(!self.lead.is_empty(), || html!("<p class=\"q-lead\">{}</p>", self.lead)),
            self.body.as_ref().map(|b| html!("<div class=\"q-corps\">{}</div>", b)),
            when(!self.acts.is_empty(), || html!("<div class=\"q-act\">{}</div>", self.acts)),
            self.after.clone(),
            foot,
            side
        )
    }

    /// Les classes de la scène : ce que la feuille change selon ce qui est derrière le texte.
    pub fn shell_class(&self) -> String {
        format!("{} {} {}", if self.scene.size == Size::None || self.qr > 0 { "sans-bloc" } else { "" }, if self.scene.picture { "clair-fond" } else { "" }, if self.scene.open > 0.0 { "q-tenu" } else { "" })
    }
    /// Sans bloc : rien n'est dessiné derrière.
    pub fn bare(&self) -> bool {
        self.scene.size == Size::None || self.qr > 0
    }
    /// L'image derrière est voulue.
    pub fn picture(&self) -> bool {
        self.scene.picture
    }
}
