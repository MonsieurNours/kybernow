//! Le prêt : ce que voit l'ami qui emprunte, ce que voit l'hôte, et l'avis qui s'affiche dans une session. Chaque moment est
//! une vue ; une demande, un code, un ajout s'ouvrent par-dessus. Règles : `docs/pret.md`, `docs/link-ui.md`.

use super::accueil::{Title, cover};
use super::manette::{Button, Pad, glyphs};
use super::parcours::{qr, tiles};
use super::dispo::{Fonction, has};
use super::{Place, Tint, bt, choix, logo, petit, picto, symbol, symbol_halves, voyant, when, window_bar};
use crate::cristal::Html;
use crate::html;
use crate::i18n::tr;
use crate::textes::{list, tx, txv};

/// Un moment du prêt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    // Chez l'ami : l'état de l'ordinateur.
    #[default]
    Free,
    Busy,
    Elsewhere,
    Locked,
    Off,
    Offline,
    // La demande et ses suites.
    Waiting,
    Declined,
    Silent,
    /// Le créneau du jour n'aura pas lieu.
    Cancelled,
    Preparing,
    // Ce qui se tape : le compte d'ami, le code, le lien reçu, l'ajout par adresse, l'invitation.
    Password,
    Code,
    Link,
    Add,
    Invitation,
    /// Regarder : choisir l'écran, puis l'image.
    Watch,
    Watching,
    // L'emprunt : l'arrivée, le lanceur, la partie, la fin.
    Arriving,
    Launcher,
    Playing,
    TakenBack,
    GivenBack,
    Dropped,
    // Chez l'hôte.
    Home,
    /// Préparer un code, puis le montrer.
    NewCode,
    HasCode,
    Request,
    Slot,
    GettingReady,
    Lent,
    TakingBack,
    Yours,
    Lost,
    Asleep,
    // Un avis dans la session de l'hôte.
    NoticeRequest,
    NoticeSlot,
    NoticeCancelled,
}

impl View {
    /// Du côté de l'hôte.
    pub fn host(self) -> bool {
        use View::*;
        matches!(self, Home | NewCode | HasCode | Request | Slot | GettingReady | Lent | TakingBack | Yours | Lost | Asleep | NoticeRequest | NoticeSlot | NoticeCancelled)
    }
    /// La vidéo est derrière : seule cette vue s'y pose, le reste est à la session.
    pub fn over_video(self) -> bool {
        use View::*;
        matches!(self, Watching | Playing | NoticeRequest | NoticeSlot | NoticeCancelled)
    }
    /// Un écran entier, sans le bloc de l'ordinateur.
    pub fn full(self) -> bool {
        use View::*;
        self.over_video() || matches!(self, Arriving | Launcher | TakenBack | GivenBack | Dropped)
    }
    /// L'ordinateur est éteint, ou ne se prête pas.
    pub fn dark(self) -> bool {
        matches!(self, View::Offline | View::Off | View::Asleep)
    }
    /// Une fenêtre s'ouvre par-dessus.
    pub fn dialog(self) -> bool {
        use View::*;
        matches!(self, Password | Code | Link | Add | Invitation | NewCode | HasCode | Request | Slot)
    }
    /// Combien de temps dure ce qui se décompte.
    pub fn lasts(self) -> f64 {
        if matches!(self, View::Lost | View::Dropped) { 900.0 } else { 120.0 }
    }
}

/// Une app permise.
#[derive(Clone, Debug, Default)]
pub struct App {
    pub title: Title,
    /// Un jeu a une grande image ; Steam et les autres apps, non.
    pub big: Option<String>,
}

/// Ce qui se lit et se tape.
#[derive(Clone, Debug, Default)]
pub struct Loan {
    /// Le prénom de l'hôte, celui de l'ami, le nom de l'ordinateur et son système.
    pub host: String,
    pub friend: String,
    pub computer: String,
    pub os: String,
    pub tint: Tint,
    pub picture: Option<String>,
    /// La suite des ordinateurs, chez l'ami : le nom qu'il lui donne, sa vignette.
    pub mine: String,
    pub thumb: Option<String>,
    /// « samedi, de 14 h à 18 h » : son créneau, ou le suivant.
    pub slot: Option<String>,
    /// « 18 h », « Encore 1 h 20 », et ce qu'il reste, de 0 à 1.
    pub until: String,
    pub remains: String,
    pub share: f32,
    /// « 16:40 »
    pub clock: String,
    /// Quand finit ce qui se décompte, à l'heure de l'app (millisecondes).
    pub ends: Option<f64>,
    /// Ce qui vient de se passer, chez l'hôte : une demande refusée, expirée, un créneau annulé ; sur une demande, pourquoi
    /// la réponse n'est pas partie.
    pub said: String,
    /// Ce qui désigne la demande montrée : une autre à sa place attend comme si elle arrivait.
    pub request: String,
    /// D'où vient la demande : « iPhone · hors de chez vous ».
    pub from: String,
    pub apps: Vec<App>,
    /// L'app choisie dans le lanceur, celle qui s'ouvre, la dernière ouverte.
    pub at: usize,
    pub opening: bool,
    pub played: Option<String>,
    /// La première image est là : « Bonne partie ».
    pub ready: bool,
    /// Rendre l'ordinateur ? La réponse est attendue.
    pub sure: bool,
    /// Le préavis court pendant la partie ; il s'annonce en grand, puis se range.
    pub notice: bool,
    // Le code à donner.
    pub code: String,
    pub qr: Option<(String, u32)>,
    pub copied: bool,
    pub duration: usize,
    /// Celle que l'ordinateur propose : elle suit ce qu'il dit tant que l'on n'en a pas choisi une autre.
    pub proposed: usize,
    pub steam: usize,
    // Ce que l'ami tape.
    pub login: String,
    pub password: String,
    pub address: String,
    pub typed: String,
    pub reveal: bool,
    pub remember: bool,
    pub wrong: bool,
    /// L'app attend une réponse : la commande principale ne se refait pas.
    pub busy: bool,
    /// Regarder : les écrans (image, définition), et celui que l'on voit.
    pub screens: Vec<(Option<String>, String)>,
    pub screen: usize,
    /// La phrase de l'app ou du cœur, à la place de celle de la vue, ou en plus.
    pub told: Option<String>,
    /// Le code montré : son lien se prépare encore, il ne se copie pas.
    pub preparing: bool,
    /// Cet appareil n'a pas de presse-papiers : le lien ne se copie pas.
    pub no_copy: bool,
    /// Ajouter avec un compte d'ami : les ordinateurs trouvés sur ce réseau (nom, adresse).
    pub near: Vec<(String, String)>,
}

fn t(k: &str) -> &'static str {
    tx(&format!("settings.lend.{k}"))
}
impl Loan {
    /// Le code à donner ; `qr` dessine son lien, une fois prêt.
    pub fn give_code(&mut self, c: &crate::lend::LendCodeUi, copied: bool, qr: impl FnOnce(&str) -> Option<(String, u32)>) {
        self.code = c.code.clone();
        self.preparing = c.relay_preparing();
        self.qr = if self.preparing { None } else { qr(&c.link) };
        let colon = if crate::i18n::english() { "" } else { "\u{a0}" };
        let lasts = format!("{}{colon}: {}.", tx("system.lend.duration"), crate::lend::lend_duration_label(c.duration));
        let steam = crate::lend::steam_line(&self.friend, c.steam);
        self.told = Some([Some(lasts.as_str()), Some(steam.as_str()), c.relay_wait_text(), c.relay_down_text()].into_iter().flatten().collect::<Vec<_>>().join(" "));
        self.copied = copied;
    }
    fn v(&self, k: &str) -> String {
        txv(&format!("settings.lend.{k}"), &[("h", &self.host), ("a", &self.friend), ("n", &self.computer)])
    }
    fn at(&self, k: &str, time: &str) -> String {
        txv(&format!("settings.lend.{k}"), &[("h", &self.host), ("a", &self.friend), ("n", &self.computer), ("t", time)])
    }
    /// « Ordinateur de Camille » ; le nom de l'ordinateur tant que l'hôte n'est pas connu.
    fn theirs(&self) -> String {
        if self.host.is_empty() { self.computer.clone() } else { self.v("sComputer") }
    }
    /// Une phrase qui finit par le prénom de l'ami ; sans prénom, la phrase seule.
    fn to_friend(&self, k: &str) -> String {
        let s = self.v(k);
        if self.friend.is_empty() { s.replace(", .", ".").trim_end_matches([',', ' ']).to_string() } else { s }
    }
    /// Ce qu'il reste, en secondes, à cette heure.
    pub fn left(&self, now: f64) -> u32 {
        self.ends.map_or(0, |e| ((e - now) / 1000.0).ceil().max(0.0) as u32)
    }
    fn games(&self) -> usize {
        self.apps.iter().filter(|a| !a.title.app).count()
    }
    /// « Steam et cinq jeux », « trois apps ».
    fn allowed(&self, by: bool) -> String {
        let n = self.games();
        let steam = n > 1 && self.apps.len() == n + 1 && self.apps.iter().any(|a| a.title.id == "steam");
        let key = match (steam, by) { (true, true) => "steamAndGamesAllowedBy", (true, _) => "steamAndGames", (_, true) => "appsAllowedBy", _ => "apps" };
        let count = if steam { n } else { self.apps.len() };
        let words = list("settings.lend.nombres");
        let s = txv(&format!("settings.lend.{key}"), &[("n", &words.get(count).map_or_else(|| count.to_string(), |w| w.to_string())), ("h", &self.host)]);
        let mut c = s.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
    }
}

pub fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

/// Le temps qui reste, en trait.
fn time(share: f64, class: &str) -> Html {
    html!("<i class=\"h-tps {}\" style=\"--p:{}%\"></i>", class, format!("{:.1}", share.clamp(0.0, 1.0) * 100.0))
}

/// La colonne à côté du bloc.
#[derive(Default)]
struct Column<'a> {
    dot: &'a str,
    state: String,
    os: &'a str,
    title: String,
    text: String,
    more: Html,
    acts: Html,
    class: &'a str,
}
fn column(c: Column) -> Html {
    html!(
        "<div class=\"h-col {}\">{}<h1>{}</h1>{}{}{}</div>",
        c.class,
        when(!c.state.is_empty(), || html!("<p class=\"h-etat\">{}<b>{}</b>{}</p>", voyant(c.dot), c.state, when(!c.os.is_empty(), || html!("<span class=\"d2\">{}</span>", c.os)))),
        c.title,
        when(!c.text.is_empty(), || html!("<p class=\"h-x\">{}</p>", c.text)),
        c.more,
        when(!c.acts.0.is_empty(), || html!("<div class=\"h-act\">{}</div>", c.acts))
    )
}
fn big(text: &str, act: &str) -> Html {
    bt(text, act, "pr gr", "")
}
fn plain(text: &str, act: &str) -> Html {
    bt(text, act, " gr", "")
}
fn main_bt(l: &Loan, text: &str, act: &str) -> Html {
    super::bt_off(text, act, "pr gr", "", l.busy)
}

fn dialog(inner: Html, class: &str, since: f64) -> Html {
    html!("<div class=\"h-voi\" data-mouv=\"voile\" data-t=\"{}\"></div><section class=\"h-dia {}\" role=\"dialog\" data-k=\"dia\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\".h-dia>*\">{}</section>", since, class, since, inner)
}

fn field(id: &str, label: &str, value: &str, class: &str, input: &str) -> Html {
    html!("<label class=\"champ {}\"><span class=\"{}\">{}</span><input data-nom=\"{}\" data-ch=\"{}\" data-a=\"champ\" data-v=\"{}\" type=\"text\" data-valeur=\"{}\" class=\"{}\"></label>", class, if class.contains("h-cinq") { "sr" } else { "" }, label, label, id, id, value, input)
}
fn password(l: &Loan, hint: &str) -> Html {
    html!(
        "<label class=\"champ h-mdp {}\"><span>{}</span><span><input data-nom=\"{}\" data-ch=\"mdp\" data-a=\"champ\" data-v=\"mdp\" type=\"{}\" data-valeur=\"{}\" placeholder=\"{}\"><button class=\"bt nu pt\" data-a=\"oeil\">{}</button></span></label>",
        if l.wrong { "faux" } else { "" },
        tx("link.start.credentials.password"),
        tx("link.start.credentials.password"),
        if l.reveal { "text" } else { "password" },
        if l.reveal { l.password.clone() } else { "•".repeat(l.password.chars().count()) },
        hint,
        tx(if l.reveal { "link.start.common.hide" } else { "link.start.common.show" })
    )
}
fn wrong(l: &Loan, key: &str) -> Html {
    let text = l.told.clone().unwrap_or_else(|| t(key).into());
    html!("<p class=\"p-err\" role=\"status\">{}</p>", if l.wrong { text } else { String::new() })
}
fn cancel(act: &str) -> Html {
    bt(tx("games.common.cancel"), act, "nu gr", "")
}

// MARK: Chez l'hôte

/// Ce que l'ami pourra ouvrir, quand la Station le dit.
fn allowed(l: &Loan) -> Html {
    if l.apps.is_empty() { return Html::default() }
    let v: Vec<Html> = l.apps.iter().take(6).map(|a| if a.title.app { html!("<i>{}</i>", picto("apps")) } else { cover(&a.title) }).collect();
    html!("<div class=\"h-per\"><span><b>{}</b><small>{}</small></span><span class=\"v\">{}</span></div>", t("allowedApps"), l.allowed(false), v)
}
fn segment(name: &str, act: &str, values: &str, on: usize) -> Html {
    html!("<div class=\"h-seg\"><span>{}</span>{}</div>", name, choix(name, &list(&format!("settings.lend.{values}")), Some(on), act, ""))
}
fn request(l: &Loan, left: u32) -> Html {
    html!("<p class=\"h-etat\">{}<span class=\"d2\">{}</span></p><h2>{}</h2><p>{}</p>{}{}{}<div class=\"h-bts\">{}{}</div>", voyant("veille"), l.from, l.v("wantsToBorrowTheComputer"), t("ifYouAcceptYourSession"), l.told.as_ref().map(|t| html!("<p>{}</p>", t)), when(!l.said.is_empty(), || html!("<p class=\"p-err\" role=\"alert\">{}</p>", l.said)), time(left as f64 / 120.0, ""), main_bt(l, tx("system.request.accept"), "accepter"), super::bt_off(tx("system.request.decline"), "refuser", "gr", "", l.busy))
}
fn slot(l: &Loan, left: u32) -> Html {
    html!("<p class=\"h-etat\">{}<b>{}</b></p><h2>{}</h2><p>{}</p>{}<div class=\"h-bts\">{}{}</div>", voyant("veille"), l.v("sTimeSlot"), l.at("theComputerIsLentTo", &clock(left)), if has(Fonction::PasCetteFois) { t("yourSessionWillCloseNot") } else { tr("Votre session se fermera.", "Your session will close.") }, time(left as f64 / 120.0, ""), big(t("gotIt"), "compris"), when(has(Fonction::PasCetteFois), || bt(t("notThisTime"), "pasfois", "gr", "")))
}
/// « Sam est prévenu. Le créneau suivant reste : samedi, de 14 h à 18 h. »
pub fn slot_cancelled(l: &Loan) -> String {
    l.slot.as_ref().map_or_else(String::new, |s| txv("settings.lend.hasBeenToldTheNext", &[("a", &l.friend), ("creneau", s)]))
}

/// La reprise, puis le retour : le titre et sa phrase, sur la page du prêt comme à l'accueil, au-dessus des titres.
pub fn words(v: View, l: &Loan, left: u32) -> (String, String) {
    if v == View::TakingBack { return (l.at("takingBackIn2", &clock(left)), l.v("isSavingTheirGame")) }
    (t("theComputerIsYoursAgain").into(), format!("{}{}", if l.said.is_empty() { String::new() } else { format!("{} ", l.said) }, if l.os.is_empty() || l.os.starts_with("Windows") { t("yourWindowsSessionStayedOpen") } else { tr("Votre session est restée ouverte, comme vous l’aviez laissée.", "Your session stayed open, just as you left it.") }))
}

fn host(v: View, l: &Loan, now: f64, since: f64, place: Place) -> Html {
    let left = l.left(now);
    let connect = || big(tx("link.home.connect"), "connecter");
    let col = match v {
        View::GettingReady => Column { dot: "veille", state: l.computer.clone(), title: l.v("gettingTheComputerReadyFor"), ..Column::default() },
        View::Lent => Column {
            state: l.computer.clone(),
            title: l.v("lentTo"),
            text: if l.until.is_empty() { String::new() } else { format!("{}.", l.at("until", &l.until)) },
            more: html!("{}<p class=\"h-x p2\">{}</p>", when(l.share > 0.0, || time(l.share as f64, "")), l.v("willHave2MinutesTo")),
            acts: plain(tx("link.home.takeBack"), "reprendre"),
            ..Column::default()
        },
        View::TakingBack => Column { dot: "veille", state: l.computer.clone(), title: words(v, l, left).0, text: words(v, l, left).1, more: time(left as f64 / 120.0, "av"), acts: plain(t("takeBackRightNow"), "toutdesuite"), ..Column::default() },
        View::Yours => Column { state: l.computer.clone(), title: words(v, l, left).0, text: words(v, l, left).1, acts: connect(), ..Column::default() },
        View::Lost => Column { dot: "alerte", state: l.v("lentTo"), title: l.v("isNoLongerConnected"), text: t("theLoanStaysOpenFor").into(), more: time(left as f64 / 900.0, ""), acts: plain(tx("link.home.takeBack"), "toutdesuite"), ..Column::default() },
        View::Asleep => Column { dot: "eteint", state: tx("games.common.offline").into(), os: &l.os, title: l.computer.clone(), acts: big(tx("link.titles.reveiller"), "reveiller"), ..Column::default() },
        _ => Column { state: tx("link.home.states.online").into(), os: &l.os, title: l.computer.clone(), text: l.said.clone(), acts: html!("{}{}", connect(), plain(tx("settings.pret.preter"), "preter")), ..Column::default() },
    };
    let over = match v {
        View::HasCode => Some(dialog(html!(
            "<h2>{}</h2><div class=\"h-code\"><div>{}<p class=\"d2\">{}</p><div class=\"h-bts\">{}{}</div></div>{}</div>{}{}<p class=\"d2\">{}</p>",
            l.v("lend"), tiles(&l.code), t("forOneSessionValidFor"),
            when(!l.no_copy, || super::bt_off(tx(if l.copied { "system.share.linkCopied" } else { "system.share.copyLink" }), "copier", "pt", if l.copied { "ok" } else { "" }, l.preparing)),
            super::bt_off(t("cancelTheCode"), "annulercode", "nu pt", "", l.busy),
            l.qr.as_ref().map(|(p, n)| qr(p, *n)), l.told.as_ref().map(|t| html!("<p class=\"{}\" role=\"status\">{}</p>", if l.wrong { "p-err" } else { "d2" }, t)), allowed(l), t("yourFriendEntersThisCode")
        ), "lar", since)),
        View::NewCode => Some(dialog(html!(
            "<h2>{}</h2>{}{}<p class=\"d2\">{}</p>{}<p class=\"h-gar\">{}</p>{}<div class=\"h-bts\">{}{}</div>",
            l.v("lend"), segment(tx("system.lend.duration"), "duree", "dureeV", l.duration), segment(tx("system.lend.steamAccount"), "steam", "steamV", l.steam),
            l.v(&format!("steamT.{}", l.steam.min(1))), allowed(l), t("aGameCanReadYour"), l.told.as_ref().map(|t| html!("<p class=\"p-err\" role=\"alert\">{}</p>", t)), main_bt(l, tx("system.lend.createACode"), "creer"), cancel("fermer")
        ), "lar", since)),
        View::Request => Some(dialog(request(l, left), "", since)),
        View::Slot => Some(dialog(slot(l, left), "", since)),
        _ => None,
    };
    html!("{}{}{}", when(place == Place::Desk, window_bar), column(col), over)
}

/// L'avis d'un prêt, en haut à droite de la session de l'hôte.
fn notice(v: View, l: &Loan, now: f64, since: f64) -> Html {
    let left = l.left(now);
    let inner = match v {
        View::NoticeRequest => request(l, left),
        View::NoticeSlot => slot(l, left),
        _ => html!("<h2>{}</h2><p>{}</p><div class=\"h-bts\">{}</div>", t("timeSlotCancelled"), l.said, bt(t("gotIt"), "compris", "gr", "")),
    };
    html!("<section class=\"h-avis nuit\" role=\"alertdialog\" data-k=\"avis\" data-mouv=\"ouvre\" data-t=\"{}\" data-items=\".h-avis>*\">{}</section>", since, inner)
}

// MARK: Chez l'ami

fn yours(l: &Loan) -> Html {
    if l.mine.is_empty() { return Html::default() }
    html!("<div class=\"h-vos\"><h2>{}</h2><span><span class=\"vg\">{}{}</span><b>{}</b></span></div>", t("yourComputers"), l.thumb.as_ref().map(|i| html!("<img src=\"{}\"></img>", i)), petit(Tint::Spectre, true), l.mine)
}

fn friend(v: View, l: &Loan, s: Shown) -> Html {
    let Shown { now, since, place, pad, .. } = s;
    let left = l.left(now);
    let state = |k: &str, dot: &'static str, text: String, acts: Html| html!("{}{}", column(Column { dot, state: t(k).into(), title: l.v("sComputer"), text: l.told.clone().filter(|_| !v.dialog()).unwrap_or(text), acts, ..Column::default() }), yours(l));
    let said = |dot: &'static str, title: String, text: String, more: Html, acts: Html| column(Column { dot, state: l.theirs(), title, text, more, acts, ..Column::default() });
    let slot = |k: &str| l.slot.as_ref().map_or_else(String::new, |s| txv(&format!("settings.lend.{k}"), &[("creneau", s)]));
    let free = || state("available", "", slot("yourTimeSlot"), super::bt_off(t("borrow"), "emprunter", "pr gr", "", l.busy));
    let empty = || html!("<div class=\"h-col vide\"><h1>{}</h1></div>", l.mine);
    let close = |main: bool| bt(tx("games.common.close"), "fermer", if main { "pr gr" } else { " gr" }, "");
    let none = Html::default;
    // Rien à faire ici : à la télé et sur une console portable, un bouton ramène à l'accueil, sans quoi rien n'a le foyer.
    let home = || if place == Place::Desk { Html::default() } else { big(tx("link.start.common.backToHome"), "fermer") };
    let page = match v {
        View::Free => free(),
        View::Busy => state("busy", "veille", l.v("isUsingItYouCan"), big(&l.v("ask"), "demander")),
        View::Elsewhere => state("lentToSomeoneElse", "veille", t("comeBackALittleLater").into(), home()),
        View::Locked => state("locked", "veille", l.v("hasToOpenTheirWindows"), home()),
        View::Off => state("lendingOff", "eteint", l.v("isntLendingThisComputerAt"), home()),
        View::Offline => html!("{}{}", column(Column { dot: "eteint", state: tx("games.common.offline").into(), title: l.v("sComputer"), text: t("theComputerIsSwitchedOff").into(), acts: home(), ..Column::default() }), yours(l)),
        View::Waiting => said("veille", l.v("waitingFor"), l.at("withoutAnAnswerTheRequest", &clock(left)), time(left as f64 / 120.0, ""), plain(tx("games.common.cancel"), "annuler")),
        View::Declined => said("eteint", l.v("declined"), t("youCanAskAnotherTime").into(), none(), close(false)),
        View::Silent => said("eteint", l.v("didntAnswer"), t("theRequestLasted2Minutes").into(), none(), html!("{}{}", big(t("askAgain"), "demander"), close(false))),
        View::Cancelled => said("eteint", l.v("isKeepingTheComputerThis"), slot("todaysTimeSlotIsCancelled"), none(), close(false)),
        View::Preparing => said("veille", t("gettingTheComputerReady").into(), String::new(), Html("<i class=\"h-att\"></i>".into()), plain(tx("games.common.cancel"), "annuler")),
        View::Password => html!("{}{}", free(), dialog(html!(
            "<h2>{}</h2><p>{}</p><form>{}{}<label class=\"h-ret\"><input type=\"checkbox\" data-a=\"retenir\" {}>{}</label>{}<div class=\"h-bts\">{}{}</div></form>",
            l.v("borrowFrom"), l.v("withTheAccountGaveYou"), field("id", t("username"), &l.login, if l.wrong { "faux" } else { "" }, ""), password(l, ""),
            if l.remember { Html("checked=\"\"".into()) } else { none() }, t("rememberThePassword"), wrong(l, "usernameOrPasswordRefused"), main_bt(l, t("borrow"), "mdpok"), cancel("fermer")
        ), "", since)),
        View::Code => html!("{}{}", empty(), dialog(html!(
            "<h2>{}</h2><p>{}</p><form>{}{}<div class=\"h-bts\">{}{}</div></form>",
            tx("system.linkMenu.joinWithACode"), l.v("theSixDigitsGaveYou"), field("code", tx("system.linkMenu.joinWithACode"), &super::consoles::halves(&l.typed, 3), if l.wrong { "h-cinq faux" } else { "h-cinq" }, "mono"),
            when(l.wrong, || wrong(l, "passwordRefused")), main_bt(l, tx("link.start.join.join"), "codeok"), cancel("fermer")
        ), "", since)),
        View::Link => html!("{}{}", empty(), dialog(html!("<div class=\"h-duo\">{}</div><h2>{}</h2><p>{}</p><div class=\"h-bts\">{}{}</div>", petit(Tint::Spectre, true), l.v("isLendingYouTheirComputer"), txv("settings.lend.itsAddedToYourHome", &[("identifiant", &l.login)]), main_bt(l, t("add"), "ajoute"), cancel("fermer")), "", since)),
        View::Add => html!("{}{}", empty(), dialog(html!(
            "<h2>{}</h2><p>{}</p><form>{}<div class=\"h-2\">{}{}</div>{}<div class=\"h-bts\">{}{}</div></form>",
            t("withAFriendAccount"), l.v("onTheSameNetworkAs"),
            html!("{}{}", when(l.near.len() > 1, || { let names: Vec<&str> = l.near.iter().map(|n| n.0.as_str()).collect(); html!("<div class=\"h-seg\"><span>{}</span>{}</div>", tx("link.start.add.onThisNetwork"), choix(tx("link.start.add.onThisNetwork"), &names, l.near.iter().position(|n| n.1 == l.address), "station", "")) }), field("adr", t("addressOfTheComputer"), &l.address, "", "mono")),
            field("id", t("username"), &l.login, "", ""), password(l, ""),
            when(l.wrong, || wrong(l, "usernameOrPasswordRefused")), main_bt(l, t("add"), "ajoute"), cancel("fermer")
        ), "lar", since)),
        View::Invitation => html!("{}{}", empty(), dialog(html!("<h2>{}</h2><p>{}</p><form>{}{}<div class=\"h-bts\">{}{}</div></form>", l.v("add2"), t("thisInvitationAddsTheComputer"), password(l, "xxxx-xxxx-xxxx"), wrong(l, "passwordRefused"), main_bt(l, t("addTheComputer"), "invok"), cancel("fermer")), "", since)),
        View::Watch => {
            let l2: Vec<Html> = l.screens.iter().enumerate().map(|(k, (i, z))| html!("<button data-a=\"ecran\" data-v=\"{}\">{}<b>{}</b><small>{}{}</small></button>", k, i.as_ref().map(|i| html!("<img src=\"{}\"></img>", i)), txv("settings.lend.screen", &[("i", &(k + 1).to_string())]), z, when(k == 0, || html!(" · {}", t("main"))))).collect();
            column(Column { state: tx("link.home.states.online").into(), title: txv("settings.lend.watch", &[("n", &l.computer.replace(' ', "\u{a0}"))]), text: l.v("youllSeeSScreenWithout"), more: html!("<h2 class=\"h-q\">{}</h2><div class=\"h-ecs\">{}</div>", t("whichScreen"), l2), class: "haut", ..Column::default() })
        }
        View::Watching => {
            let l2: Vec<Html> = (0..l.screens.len()).map(|i| html!("<button aria-pressed=\"{}\" data-a=\"ecran\" data-v=\"{}\">{}</button>", i == l.screen, i, txv("settings.lend.screen", &[("i", &(i + 1).to_string())]))).collect();
            return html!("<div class=\"h-barre nuit\" data-k=\"bar\">{}<span><b>{}</b><small>{}</small></span>{}{}</div>", symbol("share"), l.v("youreWatching"), t("spectator"), when(l2.len() > 1, || html!("<span class=\"choix\">{}</span>", l2)), bt(t("stopWatching"), "arreter", "pt", ""));
        }
        View::Arriving | View::Launcher => return launcher(v, l, now, since, pad),
        View::Playing => return when(l.notice, || taking_back(l, left)).unwrap_or_default(),
        _ => return ended(v, l, left),
    };
    html!("{}{}", when(place == Place::Desk, window_bar), page)
}

/// L'hôte reprend l'ordinateur : l'avis arrive en grand, puis se range dans le coin.
fn taking_back(l: &Loan, left: u32) -> Html {
    let first = left > 111;
    // La phrase du cœur dit la raison : repris par l'hôte, fin de la durée, fin du créneau.
    if let Some(told) = l.told.as_ref().filter(|_| first) {
        return html!("<div class=\"h-pre nuit gd\" data-k=\"pre\" role=\"status\">{}<p><b>{}</b></p></div>", time(left as f64 / 120.0, "av"), told);
    }
    let text = if first { html!("<b>{}</b><span>{}</span>", l.at("isTakingTheComputerBack", &clock(left)), t("saveYourGame")) } else { html!("<b>{}</b><span class=\"mono\">{}</span>", t("saveNow"), clock(left)) };
    html!("<div class=\"h-pre nuit {}\" data-k=\"pre\" role=\"status\">{}<p>{}</p></div>", if first { "gd" } else { "" }, time(left as f64 / 120.0, "av"), text)
}

fn ended(v: View, l: &Loan, left: u32) -> Html {
    let back = v == View::Dropped;
    let title = l.v(match v { View::TakenBack => "tookBackTheComputer", View::GivenBack => "youGaveTheComputerBack", _ => "theConnectionDropped" });
    // La fin d'une durée ou d'un créneau n'est pas une reprise : l'app le dit.
    let title = if l.said.is_empty() { title } else { l.said.clone() };
    let text = if back { l.at("theComputerWillWaitFor", &clock(left)) } else { l.to_friend("yourGamesAreClosedSee") };
    html!(
        "{}<div class=\"h-fin nuit\">{}<h1>{}</h1><p>{}</p>{}<div class=\"h-act\">{}{}</div></div>",
        l.picture.as_ref().map(|p| html!("<img class=\"h-img flou\" src=\"{}\"></img>", p)),
        logo("share"),
        title,
        l.told.clone().unwrap_or(text),
        when(back, || time(left as f64 / 900.0, "")),
        when(back, || super::bt_off(t("comeBack"), "revenir", "pr gr", "", l.busy)),
        html!("{}{}", plain(tx("games.common.close"), "fermer"), when(back && !l.said.is_empty(), || bt(tx("link.start.common.sendTheLog"), "journal", "nu gr", "")))
    )
}

/// Une arrivée qui dure peut s'annuler : le bouton paraît après ce temps.
pub const PATIENCE: f64 = 5000.0;

/// Une petite console, à l'ami le temps du prêt. Rien du bureau, ni des fichiers, ni des fenêtres.
fn launcher(v: View, l: &Loan, now: f64, since: f64, pad: Option<Pad>) -> Html {
    let arriving = v == View::Arriving;
    let app = l.apps.get(l.at);
    let game = app.is_some_and(|a| !a.title.app);
    let name = app.map_or("", |a| a.title.name.as_str());
    let last = |i: usize| i == 0 && l.apps[0].big.is_some() && !l.apps[0].title.app;
    let behind = match app.and_then(|a| a.big.as_ref()).filter(|_| game) { Some(b) => html!("<img src=\"{}\"></img>", b), None => Html("<i></i>".into()) };
    let inner = if arriving {
        let (plaster, crystal) = symbol_halves("link", Tint::Spectre);
        html!(
            "<div class=\"spl\" data-k=\"spl\"><svg viewBox=\"-1 -1 50 50\"><g class=\"a\">{}</g><g class=\"b\">{}</g></svg><p role=\"status\" class=\"{}\">{}</p>{}</div>",
            plaster, crystal, if l.ready { "bon" } else { "" }, if l.ready { l.to_friend("haveAGoodGame") } else if l.host.is_empty() { t("gettingTheComputerReady").into() } else { l.v("gettingSComputerReady") },
            when(!l.ready, || html!("<i class=\"h-att\"></i>{}", when(now >= since + PATIENCE, || html!("<div class=\"h-bts\">{}</div>", bt(tx("games.common.cancel"), "annuler", "gr", "")))))
        )
    } else if l.opening {
        html!("<div class=\"spl ouv\" data-k=\"ouv\"><h1>{}</h1><p role=\"status\">{}</p><i class=\"h-att\"></i></div>", name, l.at("opening", name))
    } else {
        let tiles: Vec<Html> = l.apps.iter().enumerate().map(|(i, a)| {
            let inner = if a.title.app { html!("<span class=\"stm\">{}<b>{}</b></span>", picto("apps"), a.title.name) } else if last(i) { html!("{}<span class=\"q\"><small>{}</small><b>{}</b></span>", a.big.as_ref().map(|b| html!("<img src=\"{}\"></img>", b)), t("lastGame"), l.at("resume", &a.title.name)) } else { cover(&a.title) };
            html!("<div role=\"listitem\"><button class=\"h-tu {}\" data-a=\"lance\" data-v=\"{}\">{}</button></div>", if last(i) { "der" } else { "" }, i, inner)
        }).collect();
        let kind = if !l.apps.is_empty() && last(l.at) { "pickUpWhereYouLeft" } else if app.is_some_and(|a| a.title.id == "steam") { "inBigPictureWithYour" } else if game { "closeItToComeBackTo" } else { "closeItToComeBack" };
        // Les signes de la manette en main ; la croix est dessinée, que toutes les polices n'ont pas.
        let keys = [Button::A, Button::B].map(|b| glyphs(pad.unwrap_or_default(), b)).into_iter().chain([vec![Html("<svg class=\"lg-s\" viewBox=\"0 0 24 24\"><path d=\"M12 3v18M3 12h18M9 6l3-3 3 3M9 18l3 3 3-3M6 9l-3 3 3 3M18 9l3 3-3 3\"></path></svg>".into())]]);
        let keys: Vec<Html> = list("settings.lend.aides").iter().zip(keys).map(|(z, k)| html!("<span><kbd>{}</kbd>{}</span>", k, z)).collect();
        html!(
            "<header>{}<div><span>{}</span><b>{}</b></div><i class=\"h-tps\" style=\"--p:{}%\"></i><b class=\"mono\">{}</b></header><div class=\"inf\"><p>{}</p><h1>{}</h1><p>{}</p><p class=\"pm\">{}</p></div><div class=\"ran\" role=\"list\">{}</div><footer><span class=\"aid\">{}</span><button class=\"bt\" data-a=\"rendre\">{}</button></footer>",
            logo("share"), l.v("lentBy"), l.remains, (l.share * 100.0).round(), l.clock,
            t(if !l.apps.is_empty() && last(l.at) { "lastGame" } else { "allowedApp" }), name, t(kind), l.allowed(true), tiles, keys, tx("link.titles.rendre")
        )
    };
    let sure = when(l.sure, || dialog(html!("<h2>{}</h2><p>{}</p><div class=\"h-bts\">{}{}</div>", l.v("giveTheComputerBackTo"), t("yourGamesWillCloseYou"), bt(tx("games.common.cancel"), "garder", "gr", ""), bt(tx("link.titles.rendre"), "ouirendre", "gr dan", "")), "", since));
    html!("<div class=\"h-lan nuit {} {}\"><div class=\"fd\" data-k=\"f{}\">{}</div><i class=\"vo\"></i>{}{}</div>", if arriving { "ar" } else { "" }, if l.opening { "ou" } else { "" }, app.map_or("", |a| a.title.id.as_str()), behind, inner, sure)
}

/// La taille des maquettes : un ordinateur, ou une télé en 1280 × 720.
pub fn reference(place: Place) -> (f32, f32) {
    if place == Place::Desk { (1280.0, 800.0) } else { (1280.0, 720.0) }
}
/// De combien l'écran d'une télé grandit pour tenir dans le sien.
pub fn scale(place: Place, size: (f32, f32)) -> f32 {
    if place == Place::Desk { 1.0 } else { let r = reference(place); (size.0 / r.0).min(size.1 / r.1) }
}

/// L'écran d'un moment du prêt, dans son cadre. `since` : la vue est là depuis.
#[derive(Clone, Copy)]
pub struct Shown {
    pub view: View,
    pub now: f64,
    pub since: f64,
    pub place: Place,
    /// La manette en main : ses signes, dans le lanceur.
    pub pad: Option<Pad>,
}

pub fn inner(s: Shown, l: &Loan) -> Html {
    let v = s.view;
    html!("<div class=\"l-ui h-ui\">{}</div>", if !v.host() { friend(v, l, s) } else if v.over_video() { notice(v, l, s.now, s.since) } else { host(v, l, s.now, s.since, s.place) })
}

pub fn stage(s: Shown, dark: bool, size: (f32, f32), margin: (f32, f32), open: bool, body: Html, typing: Option<Html>) -> Html {
    let tv = s.place != Place::Desk;
    let z = scale(s.place, size);
    let kind = if tv { "tele" } else if !s.view.host() { "ordi" } else if s.view.over_video() { "session" } else { "app" };
    let at = if tv { format!("width:{}px;height:{}px;left:0;top:0;transform:scale({z})", (size.0 / z).ceil(), (size.1 / z).ceil()) } else { format!("width:{}px;height:{}px;left:0;top:0", size.0, size.1) };
    html!(
        "<html class=\"{}\"><body><section class=\"scene on\" data-scene=\"pret\"><div class=\"ecran {}\"><div class=\"ecran h-dev {} {} {} {}\" data-d=\"{}\" data-teinte=\"{}\" style=\"{};--ray:0px;--dx:{}px;--dy:{}px\">{}<div class=\"rideau\"></div>{}</div>{}</div></section></body></html>",
        super::shell(dark || tv), if dark || tv { "nuit" } else { "" }, if s.view.host() { "hote" } else { "ami" }, if tv { "nuit" } else { "" }, if s.view.full() { "sans" } else { "" }, if s.view.over_video() { "vid" } else { "" }, kind, Tint::Spectre.name(), at, margin.0, margin.1,
        when(s.view.host() || !s.view.full(), || html!("<div class=\"bloc vif {}\"></div>", if open { "ouvre" } else { "" })), body, typing
    )
}
