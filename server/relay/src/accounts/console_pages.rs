//! L'espace du compte (docs/comptes.md, « L'espace du compte »), version 0.90 : « Vos ordinateurs »,
//! la page d'un ordinateur, « Personnes », « Familles et équipes » (membres, groupes, ordinateurs,
//! journal, déploiement), et le tour d'accueil (`/compte/bienvenue`). Des liens et des formulaires,
//! sans script : les panneaux s'ouvrent par l'ancre de l'adresse (`#ajouter`).

use kybernow_tunnel::access::{Right, Rights};

use super::super::links::{AccessLink, LINK_DAYS, LinkState};
use super::super::moves::MovePlan;
use super::super::orgs::{EnrollToken, Group, Invite, Kind, LogLine, Member, Role};
use super::super::people::Subject;
use super::super::station_groups::StationGroup;
use super::{EMAIL_ATTRS, Notice, Registration, View, button_form, duration_words, end_date, esc, hidden_input as hidden, page90, page90_head, passkey_add, passkey_button, passkey_failed, passkey_missing, pct, who};
use crate::pages::{Lang, notice_line, t};
use crate::ui::{self, Doc, Field, h, h_with};

// --- La coquille -----------------------------------------------------------------------

/// Où l'on est dans le menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Here {
    Computers,
    People,
    Families,
    Account,
}

/// « Pour bien démarrer » : les quatre étapes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Start {
    /// Une passkey ou la double authentification.
    pub protected: bool,
    /// Un ordinateur à lui.
    pub attached: bool,
    /// Un accès donné sur l'un de ses ordinateurs.
    pub opened: bool,
    /// Membre d'une famille ou d'une équipe.
    pub grouped: bool,
    /// Pas de liste : masquée par la personne (« Masquer »), ou sans objet pour elle (Membre
    /// seulement d'une famille ou d'une équipe, sans ordinateur à elle).
    pub hidden: bool,
}

impl Start {
    pub fn done(&self) -> usize {
        [self.protected, self.attached, self.opened, self.grouped].iter().filter(|d| **d).count()
    }

    /// La liste se montre : des étapes restent, et elle n'est pas masquée.
    pub fn shown(&self) -> bool {
        !self.hidden && self.done() < 4
    }
}

/// Ce que chaque page de l'espace sait de la personne.
#[derive(Debug, Clone, Default)]
pub struct Shell {
    pub name: String,
    pub email: String,
    /// Son compte gère le relais (`RELAY_MANAGERS`) : « Votre relais ».
    pub manager: bool,
    pub start: Start,
}

fn k(v: &View<'_>, key: &str) -> String {
    h(v.lang, key)
}

/// La barre du haut : le logo, le menu (ou l'adresse du relais), la personne, « Se déconnecter du compte ».
fn bar(v: &View<'_>, shell: &Shell, here: Option<Here>) -> String {
    let q = v.q();
    let middle = match here {
        Some(here) => {
            let items = [
                (Here::Computers, "ordinateurs", "relay.space.computers"),
                (Here::People, "personnes", "relay.space.peopleLabel"),
                (Here::Families, "familles", "relay.space.familiesAndTeams"),
                (Here::Account, "", "relay.space.account"),
            ];
            let items: String = items
                .into_iter()
                .map(|(at, path, key)| {
                    let slash = if path.is_empty() { "" } else { "/" };
                    let current = if at == here { " aria-current=\"page\"" } else { "" };
                    format!("<a href=\"/compte{slash}{path}{q}\"{current}>{}</a>", k(v, key))
                })
                .collect();
            format!("<nav aria-label=\"{}\">{items}</nav>", v.tr("Votre espace", "Your space"))
        }
        None => String::new(),
    };
    let host = if here.is_none() && !ui::host().is_empty() { format!("<span class=\"d2 mono\">{}</span>", esc(&ui::host())) } else { String::new() };
    let relay = if shell.manager && here.is_none() { ui::link(&format!("/gestion{q}"), "nu pt", "teams", &k(v, "admin.features.cpt.relais")) } else { String::new() };
    let name = if shell.name.trim().is_empty() { &shell.email } else { &shell.name };
    format!(
        "<div class=\"a-barre w-barre{seul}\"><a class=\"a-marq\" href=\"/compte/ordinateurs{q}\">{logo}{host}</a>{middle}<span class=\"r-moi w-sort\">{relay}<a class=\"w-qui\" href=\"/compte{q}\" title=\"{account}\">{initial}<b>{name}</b></a>{out}</span></div>",
        seul = if here.is_none() { " seule" } else { "" },
        logo = ui::logo(),
        account = k(v, "relay.space.security.accountAndSecurity"),
        initial = ui::initial(name),
        name = esc(name),
        out = button_form(v, "/compte/deconnexion", "", &ui::submit("nu pt", "", &k(v, "admin.features.cpt.sortir"), "")),
    )
}

/// Le pied, sous la hauteur de l'écran : l'autre langue, les conditions, la confidentialité.
fn foot(v: &View<'_>, here_path: &str) -> String {
    let l = format!("?lang={}", v.lang.code());
    let here = match v.appareil {
        Some(a) => format!("{here_path}{}appareil={}", if here_path.contains('?') { "&" } else { "?" }, pct(a)),
        None => here_path.to_string(),
    };
    format!(
        "<footer class=\"w-bas\">{}<a href=\"/conditions{l}\">{}</a><a href=\"/confidentialite{l}\">{}</a></footer>",
        ui::other_language(v.lang, &here),
        v.tr("Conditions", "Terms"),
        v.tr("Confidentialité", "Privacy"),
    )
}

fn space_document(v: &View<'_>, title: &str, head: &str, inner: &str) -> String {
    ui::document(v.lang, Doc { title: &format!("{title} · KyberNow Share"), description: "", head }, inner)
}

/// Une page de l'espace : la barre, le contenu, ses panneaux. `here_path` : son adresse, pour l'autre langue.
pub fn frame(v: &View<'_>, shell: &Shell, here: Here, title: &str, here_path: &str, body: &str, panels: &str) -> String {
    let inner = format!("{}<main class=\"w-page\"><div class=\"w-corps\">{body}</div></main>{panels}{}", bar(v, shell, Some(here)), foot(v, here_path));
    space_document(v, title, "", &inner)
}

/// Le titre d'une page : le titre, la phrase, ce qu'on y fait.
pub fn title(title_html: &str, text_html: &str, acts: &str) -> String {
    let text = if text_html.is_empty() { String::new() } else { format!("<p>{text_html}</p>") };
    let acts = if acts.is_empty() { String::new() } else { format!("<div class=\"act\">{acts}</div>") };
    format!("<header class=\"w-tit\"><div><h1>{title_html}</h1>{text}</div>{acts}</header>")
}

/// Le titre d'une partie, et son bouton.
fn part(title_html: &str, act: &str) -> String {
    format!("<div class=\"w-h2\"><h2>{title_html}</h2>{act}</div>")
}

/// Un avis au-dessus du contenu.
pub fn notice_top(lang: Lang, notice: &Option<Notice>) -> String {
    match notice {
        Some(n) => format!("<div class=\"w-avis\">{}</div>", notice_line(&n.text(lang), n.is_ok())),
        None => String::new(),
    }
}

/// Un avis qui mène quelque part.
pub(super) fn nudge(html: &str, href: &str, label: &str) -> String {
    format!("<div class=\"w-alerte\">{}<div><p>{html}</p><div class=\"act\">{}</div></div></div>", ui::pic("info"), ui::link(href, "pt", "", label))
}

/// Un panneau à droite, ouvert par son ancre (`#id`) ; `open` : ouvert d'office (formulaire à corriger) ;
/// `back` : la page sans panneau, où mène « Fermer ».
pub(super) fn panel(v: &View<'_>, id: &str, title_html: &str, body: &str, open: bool, back: &str) -> String {
    format!(
        "<aside class=\"w-pan{ouvert}\" id=\"{id}\" role=\"dialog\" tabindex=\"-1\" aria-labelledby=\"{id}-t\"><header><h2 id=\"{id}-t\">{title_html}</h2><a class=\"o-ic\" href=\"{href}\" aria-label=\"{close}\">{x}</a></header>{body}</aside>",
        ouvert = if open { " ouvert" } else { "" },
        href = if open { esc(back) } else { "#".into() },
        close = k(v, "admin.common.close"),
        x = ui::pic("non"),
    )
}

/// Le formulaire d'un panneau ; `fields` : ses champs, `acts` : ses boutons.
pub(super) fn panel_form(v: &View<'_>, path: &str, fields: &str, acts: &str) -> String {
    format!("<form method=\"post\" action=\"{path}{}\">{}{fields}<div class=\"act\">{acts}</div></form>", v.q(), v.csrf_field())
}

/// Ce qu'un retrait fait vraiment, dit avant de le faire (et après, dans l'avis).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loss {
    /// Les ordinateurs qui restent ouverts, et par où.
    pub still: Vec<Still>,
    /// Les autres personnes qui perdent l'accès qu'elle leur avait donné.
    pub others: Vec<String>,
}

/// Un ordinateur qui reste ouvert après le retrait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    /// L'identifiant et le nom de l'ordinateur.
    pub id: String,
    pub computer: String,
    /// « par l'équipe Atelier ».
    pub how: String,
    /// Où le retirer ; vide : quelqu'un d'autre gère cette famille ou cette équipe.
    pub href: String,
}

/// Des droits réduits, à confirmer : d'autres personnes y perdent leur accès.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lowered {
    pub name: String,
    pub email: String,
    pub rights: Rights,
    /// La fin, telle que tapée, et le fuseau du navigateur.
    pub until: String,
    pub tz: i64,
    pub others: Vec<String>,
}

/// « Léa ouvre encore : PC, par Atelier. Voir », pour un avis ou un panneau.
pub fn still_html(lang: Lang, who: &str, still: &[Still]) -> String {
    if still.is_empty() {
        return String::new();
    }
    let see = t(lang, "Le retirer là", "Remove it there");
    let list: String = still
        .iter()
        .map(|s| {
            let link = if s.href.is_empty() { String::new() } else { format!(" <a href=\"{}\">{see}<span class=\"sr\">\u{202F}: {}</span></a>", esc(&s.href), esc(&s.computer)) };
            format!("<br>{}, {}.{link}", esc(&s.computer), esc(&s.how))
        })
        .collect();
    let title = match lang {
        Lang::Fr => t(lang, &format!("{} ouvre encore :", esc(who)), ""),
        Lang::En => format!("{} can still open:", esc(who)),
    };
    format!("<b>{title}</b>{list}")
}

/// « Inès et Hugo perdent aussi l'accès que Léa leur a donné. »
fn others_html(lang: Lang, who: &str, others: &[String]) -> String {
    let names = super::names_html(lang, others);
    match (lang, others.len()) {
        (_, 0) => String::new(),
        (Lang::Fr, 1) => format!("{names} perd aussi l’accès que {} lui a donné.", esc(who)),
        (Lang::Fr, _) => format!("{names} perdent aussi l’accès que {} leur a donné.", esc(who)),
        (Lang::En, 1) => format!("{names} also loses the access {} gave them.", esc(who)),
        (Lang::En, _) => format!("{names} also lose the access {} gave them.", esc(who)),
    }
}

/// Un retrait, sous sa phrase. Quand d'autres personnes y perdent un accès (`ask`), le bouton mène
/// d'abord à un panneau qui le redit ; sinon il agit. `from` : le panneau d'où l'on vient.
#[allow(clippy::too_many_arguments)]
fn withdrawal(v: &View<'_>, panels: &mut String, from: &str, title_html: &str, text: &str, ask: bool, path: &str, fields: &str, icon: &str, label: &str, back: &str) -> String {
    if !ask {
        return format!("<p class=\"w-aide\">{text}</p>{}", button_form(v, path, fields, &ui::submit("", icon, label, "")));
    }
    let id = format!("{from}-retirer");
    let cancel = ui::link(&format!("#{from}"), "nu", "", &k(v, "admin.common.cancel"));
    let body = panel_form(v, path, &format!("<p>{text}</p>{fields}"), &format!("{}{cancel}", ui::submit("pr", icon, label, "")));
    panels.push_str(&panel(v, &id, title_html, &body, false, back));
    format!("<p class=\"w-aide\">{text}</p>{}", opens(&id, "", icon, label))
}

/// Le bouton qui ouvre un panneau.
fn opens(id: &str, class: &str, icon: &str, html: &str) -> String {
    ui::link(&format!("#{id}"), class, icon, html)
}

/// Une ligne qui mène à un panneau ou à une page.
fn nav_row(href: &str, html: &str) -> String {
    format!("<li><a href=\"{href}\"><b>{html}</b>{}</a></li>", ui::pic("suite"))
}

/// Une adresse e-mail, avec les personnes déjà connues.
fn email_input(v: &View<'_>, value: &str, error: Option<&str>, help: &str, known: &[(String, String)]) -> String {
    let attrs = if known.is_empty() { EMAIL_ATTRS.to_string() } else { format!("{EMAIL_ATTRS} list=\"connus\"") };
    let field = ui::field(&Field {
        id: "email",
        name: "email",
        label: &k(v, "relay.space.addPerson.theirEmailAddress"),
        kind: "email",
        attrs: &attrs,
        value,
        placeholder: crate::textes::text(v.lang, "relay.space.addPerson.nameExampleOrg"),
        error,
        help,
        ..Field::default()
    });
    format!("{field}{}", known_datalist("connus", known))
}

/// À côté du bouton d'une invitation : ce que la personne invitée verra de qui l'invite.
fn seen_by_guest(v: &View<'_>, form: &str) -> String {
    let note = v.tr("La personne verra votre nom et votre adresse e-mail.", "They will see your name and your email address.");
    let form = form.replacen("<button class=\"bt pr\"", "<button aria-describedby=\"vu-invite\" class=\"bt pr\"", 1);
    form.replacen("</div></form>", &format!("<p class=\"w-aide\" id=\"vu-invite\">{note}</p></div></form>"), 1)
}

/// La fin d'un accès, facultative (`tz.js` donne le fuseau du navigateur).
fn until_input(v: &View<'_>, id: &str, value: &str, error: Option<&str>) -> String {
    let field = ui::field(&Field {
        id,
        name: "fin",
        label: &k(v, "relay.space.addPerson.endOfAccessIfYou"),
        kind: "date",
        attrs: "min=\"2026-01-01\" max=\"9999-12-31\"",
        value,
        error,
        optional: true,
        ..Field::default()
    });
    format!("{field}{}", super::tz_field())
}

fn name_input(v: &View<'_>, id: &str, name: &str, value: &str, placeholder: &str) -> String {
    ui::field(&Field { id, name, label: &k(v, "relay.space.famN.name"), attrs: "maxlength=\"64\"", value, placeholder, ..Field::default() })
}

fn select(id: &str, name: &str, label: &str, options: &str) -> String {
    format!("<div class=\"champ w-champ\"><label for=\"{id}\">{label}</label><select id=\"{id}\" name=\"{name}\">{options}</select></div>")
}

fn option(value: &str, text: &str, on: bool) -> String {
    format!("<option value=\"{}\"{}>{}</option>", esc(value), if on { " selected" } else { "" }, esc(text))
}

fn fieldset(legend: &str, inner: &str) -> String {
    format!("<fieldset><legend>{legend}</legend>{inner}</fieldset>")
}

// --- Les mots --------------------------------------------------------------------------

/// « Famille » ou « Équipe ».
pub fn kind_name(lang: Lang, kind: Kind) -> String {
    match kind {
        Kind::Family => t(lang, "Famille", "Family"),
        Kind::Team => t(lang, "Équipe", "Team"),
    }
}

/// « la famille » ou « l'équipe », dans une phrase.
fn kind_the(lang: Lang, kind: Kind) -> String {
    match kind {
        Kind::Family => t(lang, "la famille", "the family"),
        Kind::Team => t(lang, "l’équipe", "the team"),
    }
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Family => "home",
        Kind::Team => "teams",
    }
}

fn count_word(lang: Lang, n: usize, fr_one: &str, fr_many: &str, en_one: &str, en_many: &str) -> String {
    match lang {
        Lang::Fr => format!("{n} {}", if n > 1 { fr_many } else { fr_one }),
        Lang::En => format!("{n} {}", if n == 1 { en_one } else { en_many }),
    }
}

pub fn people_word(lang: Lang, n: usize) -> String {
    count_word(lang, n, "personne", "personnes", "person", "people")
}

pub fn computers_word(lang: Lang, n: usize) -> String {
    count_word(lang, n, "ordinateur", "ordinateurs", "computer", "computers")
}

/// « Équipe · 6 personnes · 3 ordinateurs ».
pub fn org_words(lang: Lang, kind: Kind, people: usize, computers: usize) -> String {
    format!("{} · {} · {}", kind_name(lang, kind), people_word(lang, people), computers_word(lang, computers))
}

/// Le nom d'un droit, tel que la console le montre.
pub fn right_name(lang: Lang, r: Right) -> String {
    crate::textes::text(lang, right_keys(r).0).to_string()
}

fn right_keys(r: Right) -> (&'static str, &'static str) {
    match r {
        Right::View => ("relay.space.watch", "relay.space.seeTheScreenWithoutTouching"),
        Right::Session => ("relay.space.openTheDesktop", "relay.space.useTheWholeComputerFiles"),
        Right::Lend => ("relay.space.borrowToPlay", "relay.space.theGamesYouAllowedYour"),
        Right::Share => ("relay.space.joinYourShares", "relay.space.comeInWithoutACode"),
        Right::Admin => ("relay.space.administer", "relay.space.changeItsSettingsInAdmin"),
    }
}

/// Les droits en mots : « Ouvrir le bureau, Rejoindre vos partages ».
pub fn rights_words(lang: Lang, rights: &Rights) -> String {
    rights.iter().map(|r| right_name(lang, r)).collect::<Vec<_>>().join(", ")
}

/// Les mêmes, dans une phrase : « Ouvrir le bureau, rejoindre vos partages » ; `upper` : la première majuscule.
pub fn rights_phrase(lang: Lang, rights: &Rights, upper: bool) -> String {
    let words = rights.iter().map(|r| lower_first(&right_name(lang, r))).collect::<Vec<_>>().join(", ");
    if upper { upper_first(&words) } else { words }
}

pub(crate) fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

pub(crate) fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Le nom d'un rôle.
pub fn role_name(lang: Lang, role: Role) -> String {
    match role {
        Role::Owner => t(lang, "Propriétaire", "Owner"),
        Role::Admin => t(lang, "Administrateur", "Administrator"),
        Role::Member => t(lang, "Membre", "Member"),
    }
}

/// Un jour, comme on le dit : « 31 janvier », avec l'année s'il est loin.
pub fn day_words(lang: Lang, unix: i64, now: i64) -> String {
    let (y, m, d) = super::civil(unix);
    let month = crate::pages::month_name(lang, m);
    let year = if (unix - now).abs() < 200 * 86_400 { String::new() } else { format!(" {y}") };
    match lang {
        Lang::Fr => format!("{} {month}{year}", if d == 1 { "1er".to_string() } else { d.to_string() }),
        Lang::En => format!("{d} {month}{year}"),
    }
}

/// Un jour passé : « aujourd'hui », « hier », « le 3 décembre ».
pub fn past_day(lang: Lang, unix: i64, now: i64) -> String {
    match now.div_euclid(86_400) - unix.div_euclid(86_400) {
        0 => t(lang, "aujourd’hui", "today"),
        1 => t(lang, "hier", "yesterday"),
        _ => match lang {
            Lang::Fr => format!("le {}", day_words(lang, unix, now)),
            Lang::En => format!("on {}", day_words(lang, unix, now)),
        },
    }
}

/// « jusqu'au 31 janvier » : la fin d'un accès (minuit du lendemain).
pub fn until_words(lang: Lang, end: i64, now: i64) -> String {
    let day = day_words(lang, end - 43_200, now);
    match lang {
        Lang::Fr => t(lang, &format!("jusqu’au {day}"), ""),
        Lang::En => format!("until {day}"),
    }
}

/// Sous l'adresse d'une invitation : « Invitation envoyée hier », ou « Invitation expirée ».
pub fn invite_state(lang: Lang, sent_at: i64, now: i64) -> String {
    let expires = sent_at + super::super::people::INVITE_SECS;
    if expires <= now {
        return t(lang, "Invitation expirée", "Invitation expired");
    }
    match lang {
        Lang::Fr => t(lang, &format!("Invitation envoyée {}", past_day(lang, sent_at, now)), ""),
        Lang::En => format!("Invitation sent {}", past_day(lang, sent_at, now)),
    }
}

/// Les personnes déjà connues, pour le champ de l'adresse (`<datalist id="{id}">`) : « Prénom Nom · adresse ».
pub fn known_datalist(id: &str, known: &[(String, String)]) -> String {
    if known.is_empty() {
        return String::new();
    }
    let options: String = known
        .iter()
        .map(|(name, email)| {
            if name.is_empty() {
                format!("<option value=\"{}\"></option>", esc(email))
            } else {
                format!("<option value=\"{}\">{} · {}</option>", esc(email), esc(name), esc(email))
            }
        })
        .collect();
    format!("<datalist id=\"{id}\">{options}</datalist>")
}

/// Les cinq droits à cocher (`view`, `session`, `lend`, `share`, `admin`).
fn rights_picker(v: &View<'_>, legend: &str, checked: &Rights) -> String {
    const ORDER: [Right; 5] = [Right::View, Right::Share, Right::Lend, Right::Session, Right::Admin];
    let boxes: String = ORDER
        .iter()
        .map(|r| {
            let (name, help) = right_keys(*r);
            ui::check(r.as_str(), "1", &format!("<b>{}</b><small>{}</small>", k(v, name), k(v, help)), checked.has(*r), false, None)
        })
        .collect();
    fieldset(legend, &format!("<div class=\"w-droits\">{boxes}</div>"))
}

/// « Ouvrir Admin » (docs/comptes.md, « Admin depuis KyberNow Share ») : la page du relais qui choisit la voie.
fn admin_href(v: &View<'_>, id: &str) -> String {
    format!("/compte/admin{}&amp;id={}", v.q(), pct(id))
}

fn computer_href(v: &View<'_>, id: &str) -> String {
    format!("/compte/ordinateur{}&amp;id={}", v.q(), pct(id))
}

// --- Vos ordinateurs ---------------------------------------------------------------------

/// « Ouvrir dans le navigateur » (docs/ouvrir-dans-le-navigateur.md) et l'état de l'écran, d'après la Station
/// ([`Later::of`]). Le reste (« Réveiller », la dernière fois) est dessiné pour le banc.
#[derive(Debug, Clone, Default)]
pub struct Later {
    /// L'écran s'ouvre ici, avec ce droit : ouvrir, regarder ou rejoindre.
    pub web: Option<Right>,
    /// L'état, à la place de « En ligne » ou « Hors ligne » : sa pastille et ses mots.
    pub state: Option<(&'static str, String)>,
    /// Un autre bouton que l'ouverture : son libellé.
    pub button: Option<String>,
    /// La question avant d'ouvrir, dépliée.
    pub ask: Option<String>,
    /// Pas d'accès : le bloc est estompé.
    pub dim: bool,
    /// « Ouvert hier, pendant 1 h 12 ».
    pub last: Option<String>,
}

impl Later {
    /// L'écran de cet ordinateur, pour qui a un droit dessus : libre, occupé ou prêté, depuis quand et
    /// jusqu'à quand. Jamais qui s'en sert : le nom ne se lit que chez la Station, après la clé.
    pub fn of(lang: Lang, screen: &super::super::screens::ScreenView, now: i64) -> Later {
        let s = &screen.status;
        let secs = |at: u64| i64::try_from(at).unwrap_or(i64::MAX).saturating_sub(now);
        let since = s.since.map(|at| super::duration_words(lang, secs(at).saturating_neg()));
        let left = s.until.map(|at| super::duration_words(lang, secs(at)));
        let words = match (s.state.as_str(), lang, since, left) {
            ("busy", Lang::Fr, Some(d), _) => t(lang, &format!("Occupé depuis {d}"), ""),
            ("busy", Lang::En, Some(d), _) => format!("In use for {d}"),
            ("busy", ..) => t(lang, "Occupé", "In use"),
            ("lent", Lang::Fr, _, Some(d)) => t(lang, &format!("Prêté, encore {d}"), ""),
            ("lent", Lang::En, _, Some(d)) => format!("Lent, {d} left"),
            ("lent", ..) => t(lang, "Prêté", "Lent"),
            _ => String::new(),
        };
        // Un ordinateur prêté ne s'ouvre pas d'ici, et ne se regarde pas non plus.
        let open = s.open == "ready" && s.state != "lent";
        Later { web: open.then_some(screen.right), state: (!words.is_empty()).then_some(("veille", words)), ..Later::default() }
    }
}

/// Un ordinateur, sur « Vos ordinateurs ».
#[derive(Debug, Clone, Default)]
pub struct ComputerCard {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// Sous l'état : « Vous et 2 accès donnés », « de Léa · Ouvrir le bureau »…
    pub detail: String,
    /// Ses accès se gèrent ici.
    pub manage: bool,
    /// Le droit Administrer : « Admin ».
    pub admin: bool,
    pub later: Later,
}

#[derive(Debug, Clone, Default)]
pub struct ComputersView {
    /// Les invitations qui attendent sa réponse (REL-11).
    pub invites: usize,
    /// Le premier en grand, les autres en liste.
    pub list: Vec<ComputerCard>,
    /// Combien il en voit en tout, avant la recherche.
    pub total: usize,
    pub search: String,
    /// Une page du banc : sans « Rattacher un ordinateur » ni « Pour bien démarrer », comme dessinée.
    pub drawn: bool,
    pub shell: Shell,
}

/// Au-delà, une recherche.
pub const SEARCH_FROM: usize = 8;

/// « Ouvrir dans le navigateur », « Regarder… » ou « Rejoindre… », selon le droit, en HTML.
pub fn web_label(lang: Lang, right: Right) -> String {
    match right {
        Right::View => t(lang, "Regarder dans le navigateur", "Watch in the browser"),
        Right::Share => t(lang, "Rejoindre dans le navigateur", "Join in the browser"),
        _ => esc(crate::textes::text(lang, "admin.features.web.ouvre")),
    }
}

/// Le départ vers l'écran de cet ordinateur (`POST /compte/ecran`), dans un nouvel onglet.
fn web_button(v: &View<'_>, id: &str, computer: &str, right: Right, class: &str) -> String {
    format!(
        "<form class=\"r-web\" method=\"post\" action=\"/compte/ecran{}\" target=\"_blank\" rel=\"noopener\">{}{}<button class=\"bt web {class}\" type=\"submit\">{}<span>{}<span class=\"sr\">\u{202F}: {}</span></span>{}</button></form>",
        v.q(),
        v.csrf_field(),
        hidden("id", id),
        ui::pic("navigateur"),
        web_label(v.lang, right),
        h_with(v.lang, "admin.features.web.onglet", &[("n", computer)]),
        ui::pic("biais"),
    )
}

/// « Qui y a accès », ou « Voir » : la page de cet ordinateur.
fn computer_link(v: &View<'_>, c: &ComputerCard, class: &str) -> String {
    let label = if c.manage { k(v, "relay.space.computer.whoHasAccess") } else { v.tr("Voir", "View") };
    ui::link(&computer_href(v, &c.id), class, "", &format!("{label}<span class=\"sr\">\u{202F}: {}</span>", esc(&c.name)))
}

/// L'état d'un ordinateur : la pastille, le mot, le détail.
fn state_html(v: &View<'_>, c: &ComputerCard) -> String {
    let (dot, words) = match &c.later.state {
        Some((dot, words)) => (*dot, esc(words)),
        None if c.online => ("", k(v, "admin.features.etat.libre")),
        None => ("eteint", k(v, "admin.features.etat.eteint")),
    };
    let detail = if c.detail.is_empty() { String::new() } else { format!("<small>{}</small>", esc(&c.detail)) };
    format!("{}<span>{words}{detail}</span>", ui::dot(dot))
}

fn admin_link(v: &View<'_>, c: &ComputerCard, short: bool) -> String {
    if !(c.admin && c.online) {
        return String::new();
    }
    let label = k(v, if short { "admin.features.cpt.adminC" } else { "admin.features.cpt.admin" });
    format!(
        "<a class=\"bt nu pt\" href=\"{}\"><span aria-hidden=\"true\">{label}</span><span class=\"sr\">{}</span></a>",
        admin_href(v, &c.id),
        h_with(v.lang, "admin.features.cpt.adminDe", &[("n", &c.name)]),
    )
}

/// Ce qu'on fait d'un ordinateur ; `class` : `gr pr` pour celui du haut, `pt` dans la liste.
fn computer_act(v: &View<'_>, c: &ComputerCard, class: &str) -> String {
    let of = format!("<span class=\"sr\">\u{202F}: {}</span>", esc(&c.name));
    if let Some(right) = c.later.web {
        web_button(v, &c.id, &c.name, right, class)
    } else if let Some(label) = &c.later.button {
        format!("<button type=\"button\" class=\"bt {class}\"><span>{}{of}</span></button>", esc(label))
    } else if c.id.is_empty() {
        String::new()
    } else {
        computer_link(v, c, class)
    }
}

/// À côté de l'ouverture, le chemin vers la page de l'ordinateur ; `class` : `nu` en haut, `nu pt` dans la liste.
fn beside(v: &View<'_>, c: &ComputerCard, class: &str) -> String {
    if c.later.web.is_none() || c.id.is_empty() { String::new() } else { computer_link(v, c, class) }
}

fn computer_row(v: &View<'_>, c: &ComputerCard) -> String {
    let ask = c
        .later
        .ask
        .as_ref()
        .map(|a| format!("<div class=\"r-quand\"><p>{}</p>{}<button type=\"button\" class=\"bt nu pt\"><span>{}</span></button></div>", esc(a), web_button(v, &c.id, &c.name, Right::Session, "pt"), k(v, "admin.features.cpt.annuler")))
        .unwrap_or_default();
    let block = ui::block(c.online);
    let block = if c.later.dim { block.replacen("class=\"pb", "class=\"pb off", 1) } else { block.to_string() };
    format!(
        "<li>{block}<div><b>{}</b><p class=\"r-dit\">{}</p></div><div class=\"act\">{}{}{}</div>{ask}</li>",
        esc(&c.name),
        state_html(v, c),
        beside(v, c, "nu pt"),
        admin_link(v, c, true),
        computer_act(v, c, "pt"),
    )
}

/// « Pour bien démarrer » : ce qui reste à faire, et « Masquer ».
fn start_list(v: &View<'_>, start: &Start) -> String {
    if !start.shown() {
        return String::new();
    }
    let q = v.q();
    let steps = [
        (start.attached, "/compte/bienvenue", "&amp;etape=2", "relay.space.tour.linkYourComputer"),
        (start.protected, "/compte/proteger", "", "relay.space.tour.protectYourAccount"),
        (start.opened, "/compte/personnes", "", "relay.space.tour.openItToThePeople"),
        (start.grouped, "/compte/organisations/creer", "", "relay.space.tour.createAFamilyOrA"),
    ];
    let rows: String = steps.into_iter().filter(|s| !s.0).map(|(_, path, more, key)| nav_row(&format!("{path}{q}{more}"), &k(v, key))).collect();
    format!(
        "<li class=\"r-debut\" id=\"demarrer\">{}<ul class=\"w-liste nav\">{rows}</ul></li>",
        part(&v.tr("Pour bien démarrer", "Getting started"), &button_form(v, "/compte/demarrer/masquer", "", &ui::submit("nu pt", "", &v.tr("Masquer", "Hide"), ""))),
    )
}

pub fn computers(v: &View<'_>, c: &ComputersView, notice: Option<Notice>) -> String {
    let q = v.q();
    let heading = k(v, "admin.features.cpt.titre");
    let invites = if c.invites == 0 {
        String::new()
    } else {
        let words = match (v.lang, c.invites) {
            (Lang::Fr, 1) => "Une invitation attend votre réponse.".to_string(),
            (Lang::Fr, n) => format!("{n} invitations attendent votre réponse."),
            (Lang::En, 1) => "An invitation is waiting for your answer.".to_string(),
            (Lang::En, n) => format!("{n} invitations are waiting for your answer."),
        };
        nudge(&words, &format!("/compte/invitations{q}"), &v.tr("Voir les invitations", "See the invitations"))
    };
    let top = format!("{}{invites}", notice_top(v.lang, &notice));
    let first = match c.list.first().filter(|_| c.search.is_empty()) {
        Some(p) => {
            let last = p.later.last.as_ref().map(|l| format!("<p class=\"d2\">{}</p>", esc(l))).unwrap_or_default();
            format!(
                "<section class=\"r-une\">{}<h2>{}</h2><p class=\"r-dit\">{}</p>{last}<div class=\"act\">{}{}{}</div></section>",
                ui::block(p.online),
                esc(&p.name),
                state_html(v, p),
                computer_act(v, p, "gr pr"),
                admin_link(v, p, false),
                beside(v, p, "nu pt"),
            )
        }
        None if c.total == 0 => format!(
            "<section class=\"r-une\">{}<h2>{}</h2><p class=\"d2\">{}</p><div class=\"act\">{}</div></section>",
            ui::block(false),
            k(v, "relay.space.tour.linkYourComputer"),
            k(v, "relay.space.tour.onTheComputerOpenAdmin").split(". ").next().map(|s| format!("{}.", s.trim_end_matches('.'))).unwrap_or_default(),
            ui::link(&format!("/compte/bienvenue{q}&amp;etape=2"), "gr pr", "", &v.tr("Voir comment", "See how")),
        ),
        None => format!("<section class=\"r-une\">{}</section>", ui::block(true)),
    };
    let rest = if c.search.is_empty() { c.list.get(1..).unwrap_or_default() } else { &c.list };
    let mut rows: String = rest.iter().map(|p| computer_row(v, p)).collect();
    if !c.search.is_empty() && c.list.is_empty() {
        rows = format!("<li class=\"vide\"><p class=\"r-vide\">{}</p></li>", k(v, "admin.features.cpt.rien"));
    }
    let later = c.list.iter().any(|p| p.later.web.is_some());
    if !c.drawn {
        if c.total > 0 {
            rows.push_str(&format!(
                "<li class=\"r-plus\">{}<div><b>{}</b><p>{}</p></div><div class=\"act\">{}</div></li>",
                ui::pic("plus"),
                v.tr("Rattacher un ordinateur", "Attach a computer"),
                v.tr("Depuis Admin, sur l’ordinateur.", "From Admin, on the computer."),
                ui::link(&format!("/compte/bienvenue{q}&amp;etape=2"), "pt", "", &v.tr("Voir comment", "See how")),
            ));
        }
        rows.push_str(&start_list(v, &c.shell.start));
    }
    let search = if c.total > SEARCH_FROM || !c.search.is_empty() {
        format!(
            "<form class=\"champ r-ch2\" role=\"search\" method=\"get\" action=\"/compte/ordinateurs\"><input type=\"hidden\" name=\"lang\" value=\"{}\"><label class=\"sr\" for=\"r-cherche\">{label}</label><input id=\"r-cherche\" name=\"nom\" type=\"search\" value=\"{}\" placeholder=\"{label}\" autocomplete=\"off\" spellcheck=\"false\"></form>",
            v.lang.code(),
            esc(&c.search),
            label = k(v, "admin.features.cpt.cherche"),
        )
    } else {
        String::new()
    };
    let note = if later { format!("<p class=\"r-note\">{}</p>", k(v, "admin.features.cpt.note")) } else { String::new() };
    let list = if rows.is_empty() { String::new() } else { format!("<ul>{rows}</ul>") };
    let inner = format!(
        "{}<main class=\"r-main r-cpte\">{first}<section class=\"r-autres\"><header><h1>{heading}</h1>{search}</header>{top}{list}{note}</section></main>{}",
        bar(v, &c.shell, None),
        foot(v, "/compte/ordinateurs"),
    );
    space_document(v, &heading, "", &inner)
}

// --- Les invitations reçues (REL-11) ------------------------------------------------------

/// « Invitations » : ordinateurs, familles et équipes qui attendent sa réponse ; « Accepter », « Refuser ».
pub fn invitations(v: &View<'_>, shell: &Shell, list: &[super::super::people::PendingInvite], notice: Option<Notice>) -> String {
    let heading = v.tr("Invitations", "Invitations");
    let rows: String = list
        .iter()
        .map(|i| {
            let mut what = match (&i.rights, i.role) {
                (Some((rights, until)), _) => {
                    let until = until.map(|e| match v.lang {
                        Lang::Fr => t(v.lang, &format!(", jusqu’au {}", end_date(v.lang, e)), ""),
                        Lang::En => format!(", until {}", end_date(v.lang, e)),
                    });
                    format!("{}{}", rights_phrase(v.lang, rights, true), until.unwrap_or_default())
                }
                (None, Some(role)) => role_name(v.lang, role),
                (None, None) => String::new(),
            };
            if !i.by.is_empty() {
                what.push_str(&match v.lang {
                    Lang::Fr => format!(" · de {}", i.by),
                    Lang::En => format!(" · from {}", i.by),
                });
            }
            let fields = format!("{}{}", hidden("type", i.kind), hidden("id", &i.id.to_string()));
            let acts = button_form(
                v,
                "/compte/invitations",
                &fields,
                &format!("{}{}", ui::submit("pr pt", "", &v.tr("Accepter", "Accept"), "accepter"), ui::submit("nu pt", "", &v.tr("Refuser", "Decline"), "refuser")),
            );
            ui::row(&ui::pic(if i.rights.is_some() { "ecran" } else { "teams" }), &esc(&i.name), &esc(&what), &acts)
        })
        .collect();
    let body = if list.is_empty() {
        format!("<p class=\"w-aide\">{}</p>", v.tr("Aucune invitation en attente.", "No pending invitations."))
    } else {
        format!("<ul class=\"w-liste\">{rows}</ul>")
    };
    let page = format!(
        "{}{}<div class=\"w-col\">{body}</div>",
        title(
            &heading,
            &v.tr("Rien ne vous est ouvert avant que vous acceptiez.", "Nothing is opened to you until you accept."),
            "",
        ),
        notice_top(v.lang, &notice),
    );
    frame(v, shell, Here::Computers, &heading, "/compte/invitations", &page, "")
}

// --- Un ordinateur : qui y a accès ------------------------------------------------------

/// Ce qu'on peut changer d'un accès.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Rien : le propriétaire, ou un accès qui vient d'un groupe d'ordinateurs.
    No,
    /// Les droits d'une personne, par son adresse.
    Person(String),
    /// Ceux d'une famille, d'une équipe ou d'un groupe (`org_…`, `org_…:3`) ; vide : seulement retirer.
    Target(String),
    /// Une invitation en attente : la renvoyer, l'annuler ; quand elle expire.
    Invite(i64),
}

/// Une ligne de « Qui y a accès ».
#[derive(Debug, Clone)]
pub struct PersonRow {
    pub grant: Option<i64>,
    pub edit: Edit,
    /// Le picto (`home`, `teams`, `guests`, `lettre`) ; vide : l'initiale.
    pub icon: &'static str,
    pub name: String,
    pub detail: String,
    pub rights: Rights,
    /// La fin de l'accès, pour la garder dans le formulaire.
    pub until: Option<i64>,
    /// Ce que son retrait change vraiment.
    pub loss: Loss,
}

/// La page d'un ordinateur.
#[derive(Debug, Clone)]
pub struct PeopleView {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// Sous le nom, après l'état (« ouvert pour vous »).
    pub detail: String,
    pub rows: Vec<PersonRow>,
    /// Ses accès se gèrent ici.
    pub manage: bool,
    /// À une famille ou une équipe, pas à une personne.
    pub shared: bool,
    /// « Détacher » (propriétaire, gérant de la famille ou de l'équipe).
    pub can_detach: bool,
    /// Ses droits à lui, s'il ne gère pas.
    pub my_rights: Rights,
    /// Le droit Administrer lui est donné, sans double authentification.
    pub admin_needs_2fa: bool,
    /// « Ouvrir à » : `(valeur, libellé)` des familles, équipes et groupes possibles.
    pub targets: Vec<(String, String)>,
    /// Le formulaire « Ajouter une personne » tel qu'envoyé (adresse, droits, échéance).
    pub form: (String, Rights, String),
    /// Le droit Administrer : « Ouvrir Admin ».
    pub admin: bool,
    /// Les liens d'accès de l'ordinateur, le plus récent d'abord.
    pub links: Vec<AccessLink>,
    /// Le lien tout juste créé (adresse entière), montré une seule fois.
    pub new_link: Option<String>,
    /// Le formulaire « Créer un lien » tel qu'envoyé (droits, jours, fin de l'accès), et s'il faut le rouvrir.
    pub link_form: (Rights, i64, String),
    pub link_open: bool,
    /// Les personnes déjà connues, `(nom, adresse)`, proposées dans « Ajouter une personne ».
    pub known: Vec<(String, String)>,
    /// « Déplacer » : les destinations `(valeur, libellé)` (`moi`, `org_…`) ; vide, pas de déplacement.
    pub moves: Vec<(String, String)>,
    /// « Qui peut l'ouvrir ? », ouverte d'emblée : la famille ou l'équipe propriétaire (nom, genre),
    /// quand l'ordinateur vient d'y arriver ou après « Donner l'accès ».
    pub ask_who: Option<(String, Kind)>,
    pub now: i64,
    pub shell: Shell,
    /// Des droits réduits, à confirmer.
    pub confirm: Option<Lowered>,
    /// « Ouvrir dans le navigateur », avec ce droit.
    pub web: Option<Right>,
    /// Pourquoi ce bouton manque, et que faire, en HTML ; vide, il n'y a rien à en dire.
    pub no_web: String,
}

/// « Qui peut l'ouvrir ? » (docs/comptes.md, « Qui peut ouvrir un ordinateur de la famille ou de
/// l'équipe ») : toute la famille ou l'équipe (par défaut pour une famille), ses Propriétaires et
/// Administrateurs seulement (par défaut pour une équipe), ou choisir des personnes.
fn who_panel(v: &View<'_>, p: &PeopleView, org: &str, kind: Kind, back: &str) -> String {
    let whole = match kind {
        Kind::Family => v.tr("Toute la famille", "The whole family"),
        Kind::Team => v.tr("Toute l’équipe", "The whole team"),
    };
    let cards = [
        ui::card("qui", "tous", kind == Kind::Family, "", &whole, ""),
        ui::card("qui", "gestion", kind == Kind::Team, "", &k(v, "relay.space.team.ownersAndAdministratorsOnly"), ""),
        ui::card("qui", "choisir", false, "", &v.tr("Choisir des personnes", "Choose people"), ""),
    ]
    .concat();
    let text = match v.lang {
        Lang::Fr => t(v.lang, &format!("{} est à {}. Ses propriétaires et administrateurs peuvent toujours l’ouvrir.", p.name, org), ""),
        Lang::En => format!("{} belongs to {}. Its owners and administrators can always open it.", p.name, org),
    };
    let heading = v.tr("Qui peut l’ouvrir ?", "Who can open it?");
    let form = panel_form(v, "/compte/ordinateur/qui", &format!("{}<p class=\"w-aide\">{}</p><div class=\"w-cartes\">{cards}</div>", hidden("id", &p.id), esc(&text)), &ui::submit("pr", "", &k(v, "admin.common.save"), ""));
    panel(v, "qui", &heading, &form, true, back)
}

/// L'état d'un lien d'accès, en mots.
fn link_state(v: &View<'_>, l: &AccessLink, now: i64) -> String {
    match (l.state(now), v.lang) {
        (LinkState::Pending, Lang::Fr) => t(v.lang, &format!("expire dans {}", duration_words(v.lang, l.link_expires_at - now)), ""),
        (LinkState::Pending, Lang::En) => format!("expires in {}", duration_words(v.lang, l.link_expires_at - now)),
        (LinkState::Used, Lang::Fr) => {
            let at = past_day(v.lang, l.used_at.unwrap_or(0), now);
            if l.used_by_name.is_empty() { t(v.lang, &format!("utilisé {at}"), "") } else { t(v.lang, &format!("utilisé par {} {at}", l.used_by_name), "") }
        }
        (LinkState::Used, Lang::En) => {
            let at = past_day(v.lang, l.used_at.unwrap_or(0), now);
            if l.used_by_name.is_empty() { format!("used {at}") } else { format!("used by {} {at}", l.used_by_name) }
        }
        (LinkState::Expired, _) => v.tr("expiré", "expired"),
        (LinkState::Revoked, _) => v.tr("annulé", "cancelled"),
    }
}

/// Un secret montré une seule fois, avec « Copier » (`compte.js` montre le bouton).
fn copy_box(v: &View<'_>, value: &str) -> String {
    format!("<pre class=\"w-code\" tabindex=\"0\">{}</pre>{}", esc(value), copy_button(v, value))
}

fn copy_button(v: &View<'_>, value: &str) -> String {
    format!(
        "<button type=\"button\" class=\"bt pt\" data-copy=\"{}\" data-copied=\"{}\" hidden>{}<span>{}</span></button>",
        esc(value),
        k(v, "admin.common.linkCopied").replace(&v.tr("Lien copié", "Link copied"), &v.tr("Copié", "Copied")),
        ui::pic("lien"),
        k(v, "relay.space.deploy.copy"),
    )
}

/// La partie « Liens d'accès » d'un ordinateur, et ses panneaux (créer, annuler).
fn links_part(v: &View<'_>, p: &PeopleView, back: &str, panels: &mut String) -> String {
    let fresh = match &p.new_link {
        Some(url) => format!(
            "<div class=\"w-jeton\" role=\"status\"><p><b>{}</b></p>{}</div>",
            v.tr("Lien créé. Envoyez-le à une seule personne : il ne sera plus montré.", "Link created. Send it to one person only: it won’t be shown again."),
            copy_box(v, url),
        ),
        None => String::new(),
    };
    let rows: String = p
        .links
        .iter()
        .map(|l| {
            let state = l.state(p.now);
            let mut detail = link_state(v, l, p.now);
            if let Some(end) = l.access_expires_at.filter(|_| state == LinkState::Pending) {
                detail.push_str(&match v.lang {
                    Lang::Fr => t(v.lang, &format!(" · accès {}", until_words(v.lang, end, p.now)), ""),
                    Lang::En => format!(" · access {}", until_words(v.lang, end, p.now)),
                });
            }
            // Plusieurs liens : le début de chacun aide à les distinguer.
            if p.links.len() > 1 {
                detail.push_str(&format!(" · {}…", l.hint));
            }
            let id = format!("lien-{}", l.id);
            let act = if state == LinkState::Pending {
                let fields = format!(
                    "{}{}<p class=\"w-aide\">{}</p>",
                    hidden("id", &p.id),
                    hidden("lien", &l.id.to_string()),
                    v.tr("Il ne servira plus, même à la personne qui l’a reçu.", "It won’t work anymore, even for the person who received it."),
                );
                let form = panel_form(v, "/compte/ordinateur/liens/revoquer", &fields, &ui::submit("pr", "", &k(v, "relay.space.computer.cancelTheLink"), ""));
                panels.push_str(&panel(v, &id, &v.tr("Annuler ce lien ?", "Cancel this link?"), &form, false, back));
                opens(&id, "nu pt", "", &k(v, "relay.space.computer.cancelTheLink"))
            } else {
                String::new()
            };
            ui::row(&ui::pic("lien"), &esc(&rights_phrase(v.lang, &l.rights, true)), &esc(&detail), &act)
        })
        .collect();
    let rows = if rows.is_empty() { String::new() } else { format!("<ul class=\"w-liste\">{rows}</ul>") };
    let (rights, days, until) = &p.link_form;
    let options: String = LINK_DAYS.iter().map(|d| option(&d.to_string(), &count_word(v.lang, *d as usize, "jour", "jours", "day", "days"), d == days)).collect();
    let form = panel_form(
        v,
        "/compte/ordinateur/liens/creer",
        &format!(
            "{}{}{}{}",
            hidden("id", &p.id),
            rights_picker(v, &k(v, "relay.space.addPerson.whatTheyCanDo"), rights),
            select("jours", "jours", &v.tr("Le lien sert pendant", "The link works for"), &options),
            until_input(v, "lien-fin", until, None),
        ),
        &ui::submit("pr", "", &k(v, "relay.space.computer.createALink"), ""),
    );
    panels.push_str(&panel(v, "lien", &k(v, "relay.space.computer.createALink"), &form, p.link_open, back));
    format!(
        "{}<p class=\"w-aide\">{}</p>{fresh}{rows}",
        part(&k(v, "relay.space.computer.accessLinks"), &opens("lien", "", "lien", &k(v, "relay.space.computer.createALink"))),
        k(v, "relay.space.computer.forSomebodyWhoseAddressYou"),
    )
}

/// Le panneau d'un accès : changer les droits, retirer ; renvoyer ou annuler une invitation.
fn access_panel(v: &View<'_>, p: &PeopleView, r: &PersonRow, grant: i64, back: &str, panels: &mut String) -> String {
    let id = format!("acces-{grant}");
    let fields = format!("{}{}", hidden("id", &p.id), hidden("acces", &grant.to_string()));
    let remove = |class: &str, label: &str| button_form(v, "/compte/ordinateur/retirer", &fields, &ui::submit(class, "", label, ""));
    let body = match &r.edit {
        Edit::Invite(expires) => {
            let text = match v.lang {
                Lang::Fr => t(v.lang, &format!("Elle vaut {}. Renvoyée, elle repart pour la même durée.", until_words(v.lang, *expires + 43_200, p.now)), ""),
                Lang::En => format!("It is valid {}. Sent again, it starts over for the same time.", until_words(v.lang, *expires + 43_200, p.now)),
            };
            format!(
                "<p class=\"w-aide\">{}</p><div class=\"act\">{}{}</div>",
                if *expires <= p.now { v.tr("Elle a expiré. Vous pouvez la renvoyer.", "It has expired. You can send it again.") } else { text },
                button_form(v, "/compte/ordinateur/renvoyer", &fields, &ui::submit("pr", "envoi", &v.tr("Renvoyer l’invitation", "Resend the invitation"), "")),
                remove("", &v.tr("Annuler l’invitation", "Cancel the invitation")),
            )
        }
        edit => {
            let until = r.until.map(|e| iso_day(e - 43_200)).unwrap_or_default();
            let (path, who, help, end) = match edit {
                Edit::Person(email) => ("/compte/ordinateur/ajouter", hidden("email", email), format!("<p class=\"w-aide\">{}</p>", esc(email)), until_input(v, &format!("fin-{grant}"), &until, None)),
                Edit::Target(target) => ("/compte/ordinateur/ouvrir", hidden("a", target), String::new(), String::new()),
                _ => ("", String::new(), String::new(), String::new()),
            };
            let change = if who.is_empty() || matches!(edit, Edit::Target(t) if t.is_empty()) {
                String::new()
            } else {
                // Administrer porte les accès qu'elle a donnés : dit à côté de la case, avant de la décocher.
                let given = if r.rights.has(Right::Admin) && !r.loss.others.is_empty() {
                    let without = v.tr("Sans Administrer :", "Without Administer:");
                    format!("<p class=\"w-aide\">{without} {}</p>", others_html(v.lang, &r.name, &r.loss.others))
                } else {
                    String::new()
                };
                panel_form(
                    v,
                    path,
                    &format!("{}{who}{help}{}{given}{end}", hidden("id", &p.id), rights_picker(v, &k(v, "relay.space.addPerson.whatTheyCanDo"), &r.rights)),
                    &ui::submit("pr", "", &k(v, "admin.common.save"), ""),
                )
            };
            let name = esc(&r.name);
            let whole = matches!(edit, Edit::Target(_));
            let mut text = match (v.lang, whole, r.loss.still.is_empty()) {
                (Lang::Fr, true, _) => format!("Les membres de {name} perdent cet accès, sauf ceux qui l’ont aussi autrement."),
                (Lang::En, true, _) => format!("The members of {name} lose this access, except those who also have it another way."),
                (Lang::Fr, false, true) => format!("{name} ne pourra plus ouvrir cet ordinateur."),
                (Lang::En, false, true) => format!("{name} won’t be able to open this computer anymore."),
                (_, false, false) => still_html(v.lang, &r.name, &r.loss.still),
            };
            if !r.loss.others.is_empty() {
                text.push_str(&format!("<br>{}", others_html(v.lang, &r.name, &r.loss.others)));
            }
            let ask = whole || !r.loss.others.is_empty();
            let end = withdrawal(v, panels, &id, &name, &text, ask, "/compte/ordinateur/retirer", &fields, "", &v.tr("Retirer l’accès", "Remove the access"), back);
            format!("{change}<div class=\"w-fin\">{end}</div>")
        }
    };
    panel(v, &id, &esc(&r.name), &body, false, back)
}

/// `2027-01-31`, pour un champ de date.
fn iso_day(unix: i64) -> String {
    let (y, m, d) = super::civil(unix);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn people(v: &View<'_>, p: &PeopleView, notice: Option<Notice>) -> String {
    let back = format!("/compte/ordinateur{}&id={}", v.q(), pct(&p.id));
    let mut panels = String::new();
    let rows: String = p
        .rows
        .iter()
        .map(|r| {
            let lead = if r.icon.is_empty() { ui::initial(&r.name) } else { ui::pic(r.icon) };
            let act = match (p.manage, r.grant) {
                (true, Some(g)) if r.edit != Edit::No => {
                    let own = access_panel(v, p, r, g, &back, &mut panels);
                    panels.push_str(&own);
                    let label = if matches!(r.edit, Edit::Invite(_)) { k(v, "admin.common.cancel") } else { k(v, "admin.common.edit") };
                    opens(&format!("acces-{g}"), "pt", "", &format!("{label}<span class=\"sr\">\u{202F}: {}</span>", esc(&r.name)))
                }
                _ => String::new(),
            };
            ui::row(&lead, &esc(&r.name), &esc(&r.detail), &act)
        })
        .collect();
    let mut body = String::new();
    if p.admin_needs_2fa {
        body.push_str(&nudge(
            &v.tr("Le droit Administrer vous est donné, mais il ne compte qu’avec un compte protégé.", "The Administer right is given to you, but it only counts with a protected account."),
            &format!("/compte/proteger{}", v.q()),
            &k(v, "relay.space.tour.protectYourAccount"),
        ));
    }
    let who = k(v, "relay.space.computer.whoHasAccess");
    if p.manage {
        body.push_str(&part(&who, &opens("ajouter", "", "plus", &k(v, "relay.space.computer.addAPerson"))));
        body.push_str(&format!("<ul class=\"w-liste\">{rows}</ul>"));
        body.push_str(&links_part(v, p, &back, &mut panels));
    } else {
        let mine: String = p
            .my_rights
            .iter()
            .map(|r| {
                let (name, help) = right_keys(r);
                let icon = match r {
                    Right::View => "oeil",
                    Right::Session => "ecran",
                    Right::Lend => "pad",
                    Right::Share => "guests",
                    Right::Admin => "reglages",
                };
                ui::row(&ui::pic(icon), &k(v, name), &k(v, help), "")
            })
            .collect();
        let mine = if mine.is_empty() { format!("<p class=\"w-aide\">{}</p>", v.tr("Rien pour l’instant.", "Nothing for now.")) } else { format!("<ul class=\"w-liste\">{mine}</ul>") };
        body.push_str(&format!("{}{mine}{}<ul class=\"w-liste\">{rows}</ul>", part(&v.tr("Ce que vous pouvez y faire", "What you can do on it"), ""), part(&who, "")));
    }
    if let Some(c) = &p.confirm {
        let rights: String = c.rights.iter().map(|r| hidden(r.as_str(), "1")).collect();
        let what = match v.lang {
            Lang::Fr => t(v.lang, &format!("{} gardera : {}.", esc(&c.name), esc(&rights_phrase(v.lang, &c.rights, false))), ""),
            Lang::En => format!("{} will keep: {}.", esc(&c.name), esc(&rights_phrase(v.lang, &c.rights, false))),
        };
        let fields = [hidden("id", &p.id), hidden("email", &c.email), rights, hidden("fin", &c.until), hidden("tz", &c.tz.to_string()), hidden("confirme", "1")].concat();
        let cancel = ui::link(&esc(&back), "nu", "", &k(v, "admin.common.cancel"));
        let form = panel_form(
            v,
            "/compte/ordinateur/ajouter",
            &format!("<p>{what}<br>{}</p>{fields}", others_html(v.lang, &c.name, &c.others)),
            &format!("{}{cancel}", ui::submit("pr", "", &v.tr("Retirer Administrer", "Remove Administer"), "")),
        );
        panels.push_str(&panel(v, "sans-administrer", &esc(&c.name), &form, true, &back));
    }
    let mut settings = String::new();
    if p.manage && !p.targets.is_empty() {
        settings.push_str(&nav_row("#ouvrir", &k(v, "relay.space.computer.openItToAWhole")));
        let options: String = p.targets.iter().map(|(value, label)| option(value, label, false)).collect();
        let form = panel_form(
            v,
            "/compte/ordinateur/ouvrir",
            &format!(
                "<p class=\"w-aide\">{}</p>{}{}{}",
                v.tr("Chaque membre reçoit ces droits, et chacun de ceux qui arriveront ensuite.", "Each member gets these rights, and everyone who joins later."),
                hidden("id", &p.id),
                select("a", "a", &v.tr("À qui", "To whom"), &options),
                rights_picker(v, &v.tr("Ce qu’ils peuvent faire", "What they can do"), &Rights::new([Right::Session])),
            ),
            &ui::submit("pr", "", &v.tr("Ouvrir", "Open"), ""),
        );
        panels.push_str(&panel(v, "ouvrir", &k(v, "relay.space.computer.openItToAWhole"), &form, false, &back));
    }
    if !p.moves.is_empty() {
        let label = if p.shared { v.tr("Le déplacer", "Move it") } else { k(v, "relay.space.computer.giveItToAFamily") };
        settings.push_str(&nav_row("#deplacer", &label));
        let cards: String = p.moves.iter().enumerate().map(|(i, (value, name))| ui::card("vers", value, i == 0, "", &esc(name), "")).collect();
        let form = panel_form(
            v,
            "/compte/ordinateur/deplacer",
            &format!("<p class=\"w-aide\">{}</p>{}<div class=\"w-cartes\">{cards}</div>", v.tr("La page suivante montre ce qui change, avant de déplacer.", "The next page shows what changes, before moving."), hidden("id", &p.id)),
            &ui::submit("pr", "", &k(v, "admin.common.continue"), ""),
        );
        panels.push_str(&panel(v, "deplacer", &label, &form, false, &back));
    }
    if p.can_detach {
        let label = if p.shared { v.tr("Le détacher", "Unlink it") } else { k(v, "relay.space.computer.unlinkFromYourAccount") };
        settings.push_str(&nav_row("#detacher", &label));
        let form = panel_form(
            v,
            "/compte/ordinateurs/detacher",
            &format!(
                "<p class=\"w-aide\">{}</p>{}{}",
                v.tr("Les personnes ajoutées ici perdent leur accès. Le réseau local et les appareils ajoutés par code gardent le leur.", "The people added here lose their access. The local network and the devices added with a code keep theirs."),
                hidden("id", &p.id),
                hidden("depuis", "console"),
            ),
            &ui::submit("pr", "", &v.tr("Détacher", "Unlink"), ""),
        );
        panels.push_str(&panel(v, "detacher", &label, &form, false, &back));
    }
    if !settings.is_empty() {
        body.push_str(&format!("<h2>{}</h2><ul class=\"w-liste nav\">{settings}</ul>", k(v, "relay.space.computer.settings")));
    }
    let mut open_panel = false;
    if p.manage {
        let (email, rights, until) = &p.form;
        // Un refus : le panneau reste ouvert, l'erreur sous son champ.
        let error = notice.as_ref().filter(|n| !n.is_ok() && !email.is_empty()).map(|n| match n {
            Notice::BadEmail => ("email", super::bad_email_html(v.lang, email)),
            Notice::BadDate => ("fin", n.text(v.lang)),
            n => ("", n.text(v.lang)),
        });
        open_panel = error.is_some();
        let of = |field: &str| error.as_ref().filter(|(f, _)| *f == field).map(|(_, e)| e.as_str());
        let form = panel_form(
            v,
            "/compte/ordinateur/ajouter",
            &format!(
                "{}{}{}{}{}",
                hidden("id", &p.id),
                of("").map(|e| ui::error(e, "")).unwrap_or_default(),
                email_input(v, email, of("email"), &k(v, "relay.space.addPerson.ifThePersonAlreadyHas"), &p.known),
                rights_picker(v, &k(v, "relay.space.addPerson.whatTheyCanDo"), rights),
                until_input(v, "fin", until, of("fin")),
            ),
            &ui::submit("pr", "", &k(v, "relay.space.addPerson.sendTheInvitation"), ""),
        );
        // Le relais dit lui-même ce qui ne va pas, dans la langue de la page.
        let form = seen_by_guest(v, &form.replacen("<form ", "<form novalidate ", 1));
        panels.push_str(&panel(v, "ajouter", &k(v, "relay.space.addPerson.addAPerson"), &form, open_panel, &back));
        if let Some((org, kind)) = &p.ask_who {
            panels.push_str(&who_panel(v, p, org, *kind, &back));
        }
    }
    let state = if p.online { ("", v.tr("en ligne", "online")) } else { ("eteint", v.tr("hors ligne", "offline")) };
    let words = if p.detail.is_empty() { upper_first(&state.1) } else { format!("{} · {}", p.detail, state.1) };
    let mut acts = String::new();
    if let Some(right) = p.web {
        acts.push_str(&web_button(v, &p.id, &p.name, right, "pr"));
    }
    if p.admin && p.online {
        acts.push_str(&ui::link(&admin_href(v, &p.id), if p.web.is_some() { "" } else { "pr" }, "", &k(v, "admin.features.cpt.admin")));
    }
    let mut acts = if acts.is_empty() { String::new() } else { format!("<div class=\"act\">{acts}</div>") };
    if !p.no_web.is_empty() {
        acts.push_str(&format!("<p class=\"w-aide\">{}</p>", p.no_web));
    }
    let top = if open_panel { String::new() } else { notice_top(v.lang, &notice) };
    let page = format!(
        "<header class=\"w-otete\">{}<div><h1>{}</h1><p>{} {}</p>{acts}</div></header>{top}<div class=\"w-col\">{body}</div>",
        ui::block(p.online),
        esc(&p.name),
        ui::dot(state.0),
        esc(&words),
    );
    let here = format!("/compte/ordinateur?id={}", pct(&p.id));
    frame(v, &p.shell, Here::Computers, &esc(&p.name), &here, &page, &panels)
}

// --- Déplacer un ordinateur ---------------------------------------------------------------

/// « Ce qui change » avant de déplacer un ordinateur.
#[derive(Debug, Clone)]
pub struct MoveView {
    pub id: String,
    pub name: String,
    /// La destination : `moi` ou `org_…`, et son nom (« vous », « L'atelier »).
    pub dest: String,
    pub dest_name: String,
    pub plan: MovePlan,
    pub shell: Shell,
}

/// `POST /compte/ordinateur/deplacer` : « Ce qui change », puis « Déplacer {ordinateur} ».
pub fn move_preview(v: &View<'_>, m: &MoveView) -> String {
    let fr = |s: String| t(v.lang, &s, "");
    let plan = &m.plan;
    let mut items = String::new();
    let mut item = |icon: &str, html: String| items.push_str(&ui::row(&ui::pic(icon), &html, "", ""));
    if !plan.losing.is_empty() {
        let list = super::names_html(v.lang, &plan.losing);
        item("non", match v.lang {
            Lang::Fr => fr(format!("Perdent l’accès : {list}")),
            Lang::En => format!("Lose access: {list}"),
        });
    }
    if !plan.station_groups.is_empty() {
        let list = super::names_html(v.lang, &plan.station_groups);
        item("displays", match v.lang {
            Lang::Fr => fr(format!("Quitte les groupes d’ordinateurs : {list}")),
            Lang::En => format!("Leaves the computer groups: {list}"),
        });
    }
    if plan.pending_links > 0 {
        let n = plan.pending_links;
        item("lien", match v.lang {
            Lang::Fr => fr(format!("Liens en attente annulés : {n}")),
            Lang::En => format!("Pending links cancelled: {n}"),
        });
    }
    if items.is_empty() {
        items = ui::row(&ui::pic("ok"), &v.tr("Personne d’autre ne perd l’accès.", "No one else loses access."), "", "");
    }
    let keep = if plan.people.is_empty() {
        hidden("garder", "1")
    } else {
        let who = super::names_html(v.lang, &plan.people);
        let help = match v.lang {
            Lang::Fr => fr(format!("{who} : décochée, leur accès part aussi.")),
            Lang::En => format!("{who}: unticked, their access goes too."),
        };
        ui::check("garder", "1", &format!("{}<small>{help}</small>", v.tr("Garder les accès donnés à des personnes", "Keep the access given to people")), true, false, None)
    };
    let to = match v.lang {
        Lang::Fr => fr(format!("{} va vers {}.", esc(&m.name), esc(&m.dest_name))),
        Lang::En => format!("{} goes to {}.", esc(&m.name), esc(&m.dest_name)),
    };
    let label = match v.lang {
        Lang::Fr => fr(format!("Déplacer {}", esc(&m.name))),
        Lang::En => format!("Move {}", esc(&m.name)),
    };
    let form = format!(
        "<form method=\"post\" action=\"/compte/ordinateur/deplacer{}\">{}{}{}{keep}<div class=\"act\">{}{}</div></form>",
        v.q(),
        v.csrf_field(),
        hidden("id", &m.id),
        hidden("vers", &m.dest),
        ui::submit("pr", "", &label, "deplacer"),
        ui::link(&computer_href(v, &m.id), "nu", "", &k(v, "admin.common.cancel")),
    );
    let heading = v.tr("Ce qui change", "What changes");
    let page = format!("{}<div class=\"w-col\"><ul class=\"w-liste\">{items}</ul>{form}</div>", title(&heading, &to, ""));
    frame(v, &m.shell, Here::Computers, &heading, "/compte/ordinateurs", &page, "")
}

// --- Personnes -------------------------------------------------------------------------

/// Un ordinateur ouvert à quelqu'un, sur « Personnes ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub id: String,
    pub name: String,
    /// « ouvrir le bureau, jusqu'au 31 janvier ».
    pub words: String,
}

/// Une personne (ou une famille, une équipe, un groupe) qui a accès à l'un de ses ordinateurs.
/// Une personne n'y est qu'une fois, même ajoutée par son adresse sur un
/// ordinateur et par son compte sur un autre.
#[derive(Debug, Clone)]
pub struct Granted {
    /// `compte:12`, `adresse:…`, `org:3`, `groupe:7` : ce que « Retirer tous ses accès » envoie.
    pub key: String,
    pub name: String,
    /// Le picto ; vide : l'initiale.
    pub icon: &'static str,
    /// Une invitation en attente, en mots.
    pub detail: String,
    pub computers: Vec<Opened>,
    /// Ce que « Retirer tous ses accès » change vraiment.
    pub loss: Loss,
}

/// La page « Personnes ».
#[derive(Debug, Clone, Default)]
pub struct AllPeopleView {
    pub rows: Vec<Granted>,
    /// Ses ordinateurs, pour « Ajouter une personne » : `(identifiant, nom)`.
    pub computers: Vec<(String, String)>,
    pub shell: Shell,
}

pub fn all_people(v: &View<'_>, a: &AllPeopleView, notice: Option<Notice>) -> String {
    let heading = k(v, "relay.space.people.people");
    let back = format!("/compte/personnes{}", v.q());
    let mut panels = String::new();
    let add = k(v, "relay.space.computer.addAPerson");
    let action = match a.computers.as_slice() {
        [] => ui::link(&format!("/compte/bienvenue{}&amp;etape=2", v.q()), "pr", "plus", &v.tr("Rattacher un ordinateur", "Attach a computer")),
        [(id, _)] => ui::link(&format!("{}#ajouter", computer_href(v, id)), "pr", "plus", &add),
        list => {
            let rows: String = list.iter().map(|(id, name)| nav_row(&format!("{}#ajouter", computer_href(v, id)), &esc(name))).collect();
            panels.push_str(&panel(v, "choisir", &v.tr("Sur quel ordinateur ?", "On which computer?"), &format!("<ul class=\"w-liste nav\">{rows}</ul>"), false, &back));
            opens("choisir", "pr", "plus", &add)
        }
    };
    let rows: String = a
        .rows
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let lead = if g.icon.is_empty() { ui::initial(&g.name) } else { ui::pic(g.icon) };
            let mut lines: String = g
                .computers
                .iter()
                .map(|c| {
                    let line = t(v.lang, &format!("{} : {}", c.name, c.words), &format!("{}: {}", c.name, c.words));
                    format!("<small>{}</small>", esc(&line))
                })
                .collect();
            if !g.detail.is_empty() {
                lines.push_str(&format!("<small>{}</small>", esc(&g.detail)));
            }
            let id = format!("tout-{i}");
            // Ce qui vient d'une équipe ou d'un groupe reste : le bouton ne promet que ce qu'il fait.
            let all = if g.loss.still.is_empty() { k(v, "relay.space.people.removeAllTheirAccess") } else { v.tr("Retirer ses accès directs", "Remove their direct access") };
            let names: Vec<String> = g.computers.iter().filter(|c| !g.loss.still.iter().any(|s| s.id == c.id)).map(|c| c.name.clone()).collect();
            let whole = g.key.starts_with("org:") || g.key.starts_with("groupe:");
            let (name, list) = (esc(&g.name), super::names_html(v.lang, &names));
            let mut parts = Vec::new();
            if !names.is_empty() {
                parts.push(match (v.lang, whole) {
                    (Lang::Fr, true) => format!("Les membres de {name} n’ouvriront plus {list}, sauf ceux qui l’ouvrent aussi autrement."),
                    (Lang::Fr, false) => format!("{name} ne pourra plus ouvrir {list}."),
                    (Lang::En, true) => format!("The members of {name} won’t open {list} anymore, except those who also open it another way."),
                    (Lang::En, false) => format!("{name} won’t be able to open {list} anymore."),
                });
            }
            parts.extend([still_html(v.lang, &g.name, &g.loss.still), others_html(v.lang, &g.name, &g.loss.others)].into_iter().filter(|p| !p.is_empty()));
            let text = parts.join("<br>");
            let form = panel_form(v, "/compte/personnes/retirer", &format!("<p class=\"w-aide\">{text}</p>{}", hidden("qui", &g.key)), &ui::submit("pr", "", &all, ""));
            panels.push_str(&panel(v, &id, &esc(&g.name), &form, false, &back));
            format!("<li>{lead}<div><b>{}</b>{lines}</div>{}</li>", esc(&g.name), opens(&id, "nu pt", "", &format!("{all}<span class=\"sr\">\u{202F}: {}</span>", esc(&g.name))))
        })
        .collect();
    let list = if a.computers.is_empty() {
        format!("<p class=\"w-aide\">{}</p>", v.tr("Rattachez d’abord un ordinateur à votre compte : vous pourrez ensuite l’ouvrir à quelqu’un.", "Attach a computer to your account first: you can then open it to someone."))
    } else if rows.is_empty() {
        format!("<p class=\"w-aide\">{}</p>", v.tr("Personne d’autre que vous n’a accès à vos ordinateurs.", "Nobody but you has access to your computers."))
    } else {
        format!("<ul class=\"w-liste\">{rows}</ul>")
    };
    let page = format!("{}{}<div class=\"w-col\">{list}</div>", title(&heading, &k(v, "relay.space.people.everyoneYouHaveOpenedA"), &action), notice_top(v.lang, &notice));
    frame(v, &a.shell, Here::People, &heading, "/compte/personnes", &page, &panels)
}

// --- Familles et équipes ---------------------------------------------------------------

/// Une famille ou une équipe, sur « Familles et équipes ».
#[derive(Debug, Clone)]
pub struct OrgCard {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub role: Role,
    pub members: usize,
    pub computers: usize,
}

/// La page « Familles et équipes ».
#[derive(Debug, Clone, Default)]
pub struct FamiliesView {
    pub orgs: Vec<OrgCard>,
    pub shell: Shell,
}

pub fn families(v: &View<'_>, f: &FamiliesView) -> String {
    let heading = k(v, "relay.space.family.familiesAndTeams");
    let q = v.q();
    let rows: String = f
        .orgs
        .iter()
        .map(|o| {
            let role = k(v, if o.role.manages() { "relay.space.family.youManageIt" } else { "relay.space.family.youAreAMember" });
            format!(
                "<li><a href=\"/compte/organisation{q}&amp;id={}\">{}<span><b>{}</b><small>{}</small></span><em>{role}</em>{}</a></li>",
                pct(&o.id),
                ui::pic(kind_icon(o.kind)),
                esc(&o.name),
                org_words(v.lang, o.kind, o.members, o.computers),
                ui::pic("suite"),
            )
        })
        .collect();
    let list = if rows.is_empty() {
        format!("<p class=\"w-aide\">{}</p>", v.tr("Vous n’êtes dans aucune famille ni équipe pour l’instant.", "You aren’t in any family or team yet."))
    } else {
        format!("<ul class=\"w-liste nav grand\">{rows}</ul>")
    };
    let create = ui::link(&format!("/compte/organisations/creer{q}"), "pr", "plus", &k(v, "relay.space.family.createAFamilyOrA"));
    let page = format!("{}<div class=\"w-col\">{list}</div>", title(&heading, &k(v, "relay.space.family.bringPeopleTogetherToOpen"), &create));
    frame(v, &f.shell, Here::Families, &heading, "/compte/familles", &page, "")
}

/// « Pour qui est-ce ? » : une famille ou une équipe, son nom. `kind` : le genre déjà choisi.
pub fn create_org(v: &View<'_>, name: &str, kind: Option<Kind>, two_factor: bool, shell: &Shell, notice: Option<Notice>) -> String {
    let heading = k(v, "relay.space.famN.whoIsItFor");
    let back = format!("/compte/familles{}", v.q());
    let body = if two_factor {
        let team = kind == Some(Kind::Team);
        let cards = [
            ui::card("genre", "famille", !team, &ui::pic("home"), &k(v, "relay.space.famN.aFamily"), &k(v, "relay.space.famN.everyoneOpensTheComputersOf")),
            ui::card("genre", "equipe", team, &ui::pic("teams"), &k(v, "relay.space.famN.aTeam"), &k(v, "relay.space.famN.rolesGroupsAnAccessLog")),
        ]
        .concat();
        format!(
            "<form class=\"w-col\" method=\"post\" action=\"/compte/organisations/creer{}\">{}<div class=\"w-cartes\" role=\"radiogroup\" aria-label=\"{heading}\">{cards}</div>{}<div class=\"act\">{}{}</div></form>",
            v.q(),
            v.csrf_field(),
            name_input(v, "nom", "nom", name, ""),
            ui::submit("pr", "", &k(v, "relay.space.famN.create"), ""),
            ui::link(&back, "nu", "", &k(v, "admin.common.cancel")),
        )
    } else {
        format!(
            "<div class=\"w-col\">{}</div>",
            nudge(
                &v.tr("Pour gérer une famille ou une équipe, protégez d’abord votre compte.", "To manage a family or team, protect your account first."),
                &format!("/compte/proteger{}", v.q()),
                &k(v, "relay.space.tour.protectYourAccount"),
            )
        )
    };
    let page = format!("{}{}{body}", title(&heading, "", ""), notice_top(v.lang, &notice));
    frame(v, shell, Here::Families, &heading, "/compte/organisations/creer", &page, "")
}

// --- Une famille ou une équipe ----------------------------------------------------------

/// L'onglet de la page d'une famille ou d'une équipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Members,
    Groups,
    Computers,
    Log,
    Deploy,
}

impl Tab {
    pub fn parse(s: &str) -> Tab {
        match s {
            "groupes" => Tab::Groups,
            "ordinateurs" => Tab::Computers,
            "journal" => Tab::Log,
            _ => Tab::Members,
        }
    }
}

/// Un ordinateur de la famille ou de l'équipe.
#[derive(Debug, Clone)]
pub struct OrgComputer {
    pub id: String,
    pub name: String,
    pub online: bool,
    /// À qui il est ouvert, en mots (« Ouvert au groupe Image »).
    pub access: String,
    /// « Donner l'accès » : personne d'autre que ceux qui gèrent n'y a accès.
    pub closed: bool,
    /// Le droit Administrer : « Admin ».
    pub admin: bool,
    /// « Ouvrir dans le navigateur », avec ce droit.
    pub web: Option<Right>,
}

/// La page d'une famille ou d'une équipe.
#[derive(Debug, Clone)]
pub struct OrgView {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub role: Role,
    /// Propriétaire ou Administrateur, avec la double authentification.
    pub manage: bool,
    /// Propriétaire ou Administrateur, sans la double authentification.
    pub needs_2fa: bool,
    pub tab: Tab,
    pub me: i64,
    pub members: Vec<Member>,
    pub invites: Vec<Invite>,
    pub groups: Vec<Group>,
    /// Les ordinateurs ouverts à chaque groupe de personnes : `(groupe, noms)`.
    pub group_opens: Vec<(i64, Vec<String>)>,
    pub computers: Vec<OrgComputer>,
    /// Les groupes d'ordinateurs.
    pub station_groups: Vec<StationGroup>,
    /// « Ouvrir ce groupe » : `(valeur, libellé)` de toute la famille ou l'équipe, ses groupes, ses membres.
    pub group_targets: Vec<(String, String)>,
    pub log: Vec<LogLine>,
    /// Les personnes déjà connues, `(nom, adresse)`, proposées dans « Inviter un membre ».
    pub known: Vec<(String, String)>,
    /// Ceux qui perdraient l'accès donné par un membre, s'il partait : `(compte, noms)`.
    pub member_losses: Vec<(i64, Vec<String>)>,
    pub now: i64,
    pub shell: Shell,
}

/// Le haut de la page : le nom, le rôle, les onglets ; `text` : une clé d'onglet.
fn org_top(v: &View<'_>, id: &str, name: &str, kind: Kind, role: Role, manage: bool, current: Tab) -> String {
    let q_id = format!("{}&amp;id={}", v.q(), pct(id));
    let mut tabs = vec![(Tab::Members, "vue=membres", 0), (Tab::Groups, "vue=groupes", 1), (Tab::Computers, "vue=ordinateurs", 2)];
    if manage {
        tabs.push((Tab::Log, "vue=journal", 3));
        if kind == Kind::Team {
            tabs.push((Tab::Deploy, "", 4));
        }
    }
    let tabs: String = tabs
        .into_iter()
        .map(|(tab, view, i)| {
            let href = if tab == Tab::Deploy { format!("/compte/organisation/deployer{q_id}") } else { format!("/compte/organisation{q_id}&amp;{view}") };
            format!("<a href=\"{href}\"{}>{}</a>", if tab == current { " aria-current=\"page\"" } else { "" }, k(v, TAB_NAMES[i]))
        })
        .collect();
    let you = match role {
        Role::Owner => k(v, "relay.space.team.youAreAnOwner"),
        Role::Admin => v.tr("Vous êtes administrateur", "You are an administrator"),
        Role::Member => v.tr("Vous êtes membre", "You are a member"),
    };
    format!("{}<nav class=\"w-ong\" aria-label=\"{}\">{tabs}</nav>", title(&esc(name), &you, ""), esc(name))
}

const TAB_NAMES: [&str; 5] = ["relay.space.team.tabs.0", "relay.space.team.tabs.1", "relay.space.team.tabs.2", "relay.space.team.tabs.3", "relay.space.team.tabs.4"];

/// Un formulaire qui revient sur un panneau (l'ancre suit la réponse).
fn form_at(v: &View<'_>, path: &str, anchor: &str, fields: &str, button: &str) -> String {
    let q = v.q();
    button_form(v, path, fields, button).replacen(&format!("action=\"{path}{q}\""), &format!("action=\"{path}{q}#{anchor}\""), 1)
}

/// Les rôles à choisir ; un Administrateur ne nomme pas de Propriétaire.
fn role_cards(v: &View<'_>, current: Role, allow_owner: bool) -> String {
    let cards: String = Role::ALL
        .iter()
        .filter(|r| allow_owner || **r != Role::Owner || current == Role::Owner)
        .map(|r| {
            let help = match r {
                Role::Owner => v.tr("Peut tout faire, y compris nommer d’autres propriétaires.", "Can do everything, including naming other owners."),
                Role::Admin => v.tr("Gère les membres, les groupes et les ordinateurs.", "Manages the members, the groups and the computers."),
                Role::Member => v.tr("Ouvre les ordinateurs qu’on lui a donnés.", "Opens the computers they were given."),
            };
            ui::card("role", r.as_str(), *r == current, "", &role_name(v.lang, *r), &help)
        })
        .collect();
    format!("<div class=\"w-cartes\">{cards}</div>")
}

fn members_tab(v: &View<'_>, o: &OrgView, back: &str, panels: &mut String) -> String {
    let id_field = hidden("id", &o.id);
    let mut rows = String::new();
    for m in &o.members {
        let protected = if m.two_factor { v.tr("compte protégé", "protected account") } else { v.tr("compte pas encore protégé", "account not protected yet") };
        let name = if m.account == o.me && o.members.iter().filter(|x| x.name == m.name).count() > 1 {
            format!("{} ({})", esc(&m.name), v.tr("vous", "you"))
        } else {
            esc(&m.name)
        };
        // Un Administrateur ne touche pas aux Propriétaires ; seul un Propriétaire en nomme.
        let editable = o.manage && (o.role == Role::Owner || m.role != Role::Owner);
        let act = if editable && m.account != o.me {
            let id = format!("membre-{}", m.account);
            let fields = format!("{id_field}{}", hidden("compte", &m.account.to_string()));
            let groups = if m.groups.is_empty() { String::new() } else { format!(" · {}", esc(&m.groups.join(", "))) };
            let form = panel_form(
                v,
                "/compte/organisation/role",
                &format!("{fields}<p class=\"w-aide\">{}{groups}</p>{}", esc(&m.email), role_cards(v, m.role, o.role == Role::Owner)),
                &ui::submit("pr", "", &k(v, "admin.common.save"), ""),
            );
            let remove = match v.lang {
                Lang::Fr => t(v.lang, &format!("Retirer de {}", kind_the(v.lang, o.kind)), ""),
                Lang::En => format!("Remove from {}", kind_the(v.lang, o.kind)),
            };
            let others = o.member_losses.iter().find(|(a, _)| *a == m.account).map(|(_, l)| l.as_slice()).unwrap_or_default();
            let mut text = match (v.lang, o.kind) {
                (Lang::Fr, Kind::Family) => format!("{} perd les accès que la famille lui donne, et quitte ses groupes.", esc(&m.name)),
                (Lang::Fr, Kind::Team) => format!("{} perd les accès que l’équipe lui donne, et quitte ses groupes.", esc(&m.name)),
                (Lang::En, _) => format!("{} loses the access {} gives them, and leaves its groups.", esc(&m.name), kind_the(v.lang, o.kind)),
            };
            if !others.is_empty() {
                text.push_str(&format!("<br>{}", others_html(v.lang, &m.name, others)));
            }
            let end = withdrawal(v, panels, &id, &name, &text, !others.is_empty(), "/compte/organisation/retirer", &fields, "", &remove, back);
            let form = format!("{form}<div class=\"w-fin\">{end}</div>");
            panels.push_str(&panel(v, &id, &name, &form, false, back));
            opens(&id, "pt", "", &format!("{}<span class=\"sr\">\u{202F}: {name}</span>", k(v, "relay.space.team.changeRole")))
        } else {
            String::new()
        };
        let mark = if m.mark.is_empty() { String::new() } else { format!(" · {}", esc(&m.mark)) };
        rows.push_str(&ui::row(&ui::initial(&m.name), &name, &format!("{} · {protected}{mark}", role_name(v.lang, m.role)), &act));
    }
    for i in &o.invites {
        let act = if o.manage {
            let id = format!("invitation-{}", i.id);
            let fields = format!("{id_field}{}", hidden("invitation", &i.id.to_string()));
            let body = format!(
                "<p class=\"w-aide\">{}</p><div class=\"act\">{}{}</div>",
                esc(&i.email),
                button_form(v, "/compte/organisation/renvoyer", &fields, &ui::submit("pr", "envoi", &v.tr("Renvoyer l’invitation", "Resend the invitation"), "")),
                button_form(v, "/compte/organisation/retirer", &fields, &ui::submit("", "", &v.tr("Annuler l’invitation", "Cancel the invitation"), "")),
            );
            panels.push_str(&panel(v, &id, &v.tr("Une invitation en attente", "A pending invitation"), &body, false, back));
            opens(&id, "pt", "", &format!("{}<span class=\"sr\">\u{202F}: {}</span>", k(v, "admin.common.cancel"), esc(&i.email)))
        } else {
            String::new()
        };
        rows.push_str(&ui::row(&ui::pic("lettre"), &esc(&i.email), &format!("{} · {}", role_name(v.lang, i.role), lower_first(&invite_state(v.lang, i.sent_at, o.now))), &act));
    }
    let invite = if o.manage {
        let form = panel_form(
            v,
            "/compte/organisation/inviter",
            &format!("{id_field}{}{}", email_input(v, "", None, "", &o.known), fieldset(&v.tr("Son rôle", "Their role"), &role_cards(v, Role::Member, o.role == Role::Owner))),
            &ui::submit("pr", "", &k(v, "relay.space.addPerson.sendTheInvitation"), ""),
        );
        panels.push_str(&panel(v, "inviter", &k(v, "relay.space.team.inviteAMember"), &seen_by_guest(v, &form), false, back));
        opens("inviter", "pr", "plus", &k(v, "relay.space.team.inviteAMember"))
    } else {
        String::new()
    };
    let the = kind_the(v.lang, o.kind);
    let mut settings = String::new();
    if o.manage && o.role == Role::Owner {
        let label = v.tr("Changer le nom", "Change the name");
        settings.push_str(&nav_row("#renommer", &label));
        let form = panel_form(v, "/compte/organisation/renommer", &format!("{id_field}{}", name_input(v, "nom-org", "nom", &o.name, "")), &ui::submit("pr", "", &k(v, "admin.common.save"), ""));
        panels.push_str(&panel(v, "renommer", &label, &form, false, back));
    }
    let leave = match v.lang {
        Lang::Fr => t(v.lang, &format!("Quitter {the}"), ""),
        Lang::En => format!("Leave {the}"),
    };
    if let Some(me) = o.members.iter().find(|m| m.account == o.me).filter(|_| o.manage) {
        let label = v.tr("Changer votre rôle", "Change your role");
        settings.push_str(&nav_row("#votre-role", &label));
        let form = panel_form(
            v,
            "/compte/organisation/role",
            &format!("{id_field}{}{}", hidden("compte", &me.account.to_string()), role_cards(v, me.role, o.role == Role::Owner)),
            &ui::submit("pr", "", &k(v, "admin.common.save"), ""),
        );
        panels.push_str(&panel(v, "votre-role", &label, &form, false, back));
    }
    settings.push_str(&nav_row("#quitter", &leave));
    let form = panel_form(
        v,
        "/compte/organisation/quitter",
        &format!("{id_field}<p class=\"w-aide\">{}</p>", v.tr("Vous perdez les accès qu’elle vous donne. Quelqu’un devra vous inviter pour revenir.", "You lose the access it gives you. Someone will have to invite you back.")),
        &ui::submit("pr", "", &leave, ""),
    );
    panels.push_str(&panel(v, "quitter", &leave, &form, false, back));
    format!(
        "{}<ul class=\"w-liste\">{rows}</ul><p class=\"w-aide\" id=\"roles\">{}</p><h2>{}</h2><ul class=\"w-liste nav\">{settings}</ul>",
        part(&k(v, TAB_NAMES[0]), &invite),
        k(v, "relay.space.team.anOwnerCanDoEverything"),
        k(v, "relay.space.computer.settings"),
    )
}

/// « Dans le groupe » et « Retirer », ou « Ajouter » : une ligne d'un panneau de groupe.
#[allow(clippy::too_many_arguments)]
fn inside_row(v: &View<'_>, lead: &str, name: &str, detail: &str, inside: bool, path: &str, anchor: &str, fields: &str) -> String {
    let fields = format!("{fields}{}", hidden("action", if inside { "retirer" } else { "ajouter" }));
    let label = if inside { k(v, "admin.common.remove") } else { k(v, "admin.common.add") };
    let button = ui::submit("pt", if inside { "ok" } else { "plus" }, &format!("{label}<span class=\"sr\">\u{202F}: {name}</span>"), "");
    ui::row(lead, name, detail, &form_at(v, path, anchor, &fields, &button))
}

fn groups_tab(v: &View<'_>, o: &OrgView, back: &str, panels: &mut String) -> String {
    let id_field = hidden("id", &o.id);
    let rows: String = o
        .groups
        .iter()
        .map(|g| {
            let names: Vec<&str> = g.members.iter().map(|(_, n)| n.as_str()).collect();
            let who = if names.is_empty() { v.tr("personne pour l’instant", "nobody yet") } else { names.join(", ") };
            let opened = o.group_opens.iter().find(|(id, _)| *id == g.id).map(|(_, l)| l.as_slice()).unwrap_or_default();
            let detail = match (opened, v.lang) {
                ([], _) => v.tr("Aucun ordinateur ne lui est ouvert", "No computer is open to it"),
                (list, Lang::Fr) => t(v.lang, &format!("Ouvre{} {}", if names.len() == 1 { "" } else { "nt" }, super::names_html(v.lang, list)), ""),
                (list, Lang::En) => format!("Open{} {}", if names.len() == 1 { "s" } else { "" }, super::names_html(v.lang, list)),
            };
            let act = if o.manage {
                let id = format!("groupe-{}", g.id);
                let group = hidden("groupe", &g.id.to_string());
                let members: String = o
                    .members
                    .iter()
                    .map(|m| {
                        let inside = g.members.iter().any(|(a, _)| *a == m.account);
                        inside_row(v, &ui::initial(&m.name), &esc(&m.name), &esc(&m.email), inside, "/compte/organisation/groupes/membre", &id, &format!("{id_field}{group}{}", hidden("compte", &m.account.to_string())))
                    })
                    .collect();
                let who: Vec<String> = g.members.iter().map(|(_, n)| n.clone()).collect();
                let loses = !who.is_empty() && !opened.is_empty();
                let text = match (loses, v.lang) {
                    (false, _) => v.tr("Personne ne perd d’accès : ce groupe n’en donne aucun.", "Nobody loses access: this group gives none."),
                    (true, Lang::Fr) => format!(
                        "{} {} l’accès à {}, sauf si cet accès vient aussi d’ailleurs.",
                        super::names_html(v.lang, &who),
                        if who.len() == 1 { "perd" } else { "perdent" },
                        super::names_html(v.lang, opened)
                    ),
                    (true, Lang::En) => format!(
                        "{} {} access to {}, unless it also comes from elsewhere.",
                        super::names_html(v.lang, &who),
                        if who.len() == 1 { "loses" } else { "lose" },
                        super::names_html(v.lang, opened)
                    ),
                };
                let delete = withdrawal(v, panels, &id, &esc(&g.name), &text, loses, "/compte/organisation/groupes/supprimer", &format!("{id_field}{group}"), "corbeille", &v.tr("Supprimer le groupe", "Delete the group"), back);
                let body = format!(
                    "<p class=\"w-aide\">{}</p><ul class=\"w-liste\">{members}</ul><p class=\"w-aide\">{}</p><div class=\"w-fin\">{delete}</div>",
                    v.tr("Chacun reçoit aussitôt les accès du groupe, ou les perd.", "Each one gets the group’s access right away, or loses it."),
                    v.tr("Pour lui ouvrir un ordinateur : la page de l’ordinateur, « Ouvrir à toute une famille ou une équipe ».", "To open a computer to it: the computer’s page, “Open it to a whole family or team”."),
                );
                panels.push_str(&panel(v, &id, &esc(&g.name), &body, false, back));
                opens(&id, "pt", "", &format!("{}<span class=\"sr\">\u{202F}: {}</span>", k(v, "admin.common.edit"), esc(&g.name)))
            } else {
                String::new()
            };
            ui::row(&ui::pic("guests"), &format!("{} · {}", esc(&g.name), esc(&who)), &detail, &act)
        })
        .collect();
    let create = if o.manage {
        let example = if o.kind == Kind::Family { v.tr("Les enfants", "The kids") } else { v.tr("Image", "Picture") };
        let form = panel_form(v, "/compte/organisation/groupes/creer", &format!("{id_field}{}", name_input(v, "nom-groupe", "nom", "", &example)), &ui::submit("pr", "", &k(v, "relay.space.famN.create"), ""));
        panels.push_str(&panel(v, "groupe", &k(v, "relay.space.team.createAGroup"), &form, false, back));
        opens("groupe", "pr", "plus", &k(v, "relay.space.team.createAGroup"))
    } else {
        String::new()
    };
    let list = if rows.is_empty() { String::new() } else { format!("<ul class=\"w-liste\">{rows}</ul>") };
    format!("{}<p class=\"w-aide\">{}</p>{list}", part(&k(v, TAB_NAMES[1]), &create), k(v, "relay.space.team.aGroupBringsTogetherMembers"))
}

/// À qui un groupe d'ordinateurs est ouvert, en mots.
fn group_grant_who(v: &View<'_>, subject: &Subject, kind: Kind) -> String {
    match subject {
        Subject::Org { .. } => match kind {
            Kind::Family => v.tr("Toute la famille", "The whole family"),
            Kind::Team => v.tr("Toute l’équipe", "The whole team"),
        },
        Subject::Group { name, .. } => match v.lang {
            Lang::Fr => t(v.lang, &format!("Groupe {name}"), ""),
            Lang::En => format!("{name} group"),
        },
        Subject::Person { name, email, .. } => crate::accounts::store::shown_name(name, email),
        Subject::Invite { email } => email.clone(),
    }
}

/// Les groupes d'ordinateurs : leurs droits valent pour chacun de leurs ordinateurs, présents et à venir.
fn station_groups_part(v: &View<'_>, o: &OrgView, back: &str, panels: &mut String) -> String {
    if o.station_groups.is_empty() && !o.manage {
        return String::new();
    }
    let id_field = hidden("id", &o.id);
    let rows: String = o
        .station_groups
        .iter()
        .map(|g| {
            let names: Vec<&str> = g.stations.iter().map(|(_, n)| n.as_str()).collect();
            let inside = if names.is_empty() { v.tr("aucun ordinateur", "no computer") } else { names.join(", ") };
            let opened: Vec<String> = g.grants.iter().map(|gr| group_grant_who(v, &gr.subject, o.kind)).collect();
            let detail = if opened.is_empty() {
                v.tr("Ouvert à personne pour l’instant", "Not open to anyone yet")
            } else {
                match v.lang {
                    Lang::Fr => t(v.lang, &format!("Ouvert : {}", opened.join(", ")), ""),
                    Lang::En => format!("Open: {}", opened.join(", ")),
                }
            };
            let act = if o.manage {
                let id = format!("ordinateurs-{}", g.id);
                let group = hidden("groupe", &g.id.to_string());
                let computers: String = o
                    .computers
                    .iter()
                    .map(|c| {
                        let inside = g.stations.iter().any(|(s, _)| *s == c.id);
                        inside_row(v, ui::block(c.online), &esc(&c.name), "", inside, "/compte/organisation/groupes-ordinateurs/ordinateur", &id, &format!("{id_field}{group}{}", hidden("ordinateur", &c.id)))
                    })
                    .collect();
                let computers = if computers.is_empty() { format!("<p class=\"w-aide\">{}</p>", v.tr("Aucun ordinateur pour l’instant.", "No computers yet.")) } else { format!("<ul class=\"w-liste blocs\">{computers}</ul>") };
                let grants: String = g
                    .grants
                    .iter()
                    .map(|gr| {
                        let mut detail = rights_phrase(v.lang, &gr.rights, true);
                        if let Some(end) = gr.expires_at {
                            detail.push_str(&format!(", {}", if gr.expired(o.now) { v.tr("terminé", "ended") } else { until_words(v.lang, end, o.now) }));
                        }
                        let remove = form_at(
                            v,
                            "/compte/organisation/groupes-ordinateurs/retirer",
                            &id,
                            &format!("{id_field}{group}{}", hidden("acces", &gr.id.to_string())),
                            &ui::submit("pt", "", &k(v, "admin.common.remove"), ""),
                        );
                        ui::row(&ui::pic("guests"), &esc(&group_grant_who(v, &gr.subject, o.kind)), &esc(&detail), &remove)
                    })
                    .collect();
                let grants = if grants.is_empty() { String::new() } else { format!("<ul class=\"w-liste\">{grants}</ul>") };
                let options: String = o.group_targets.iter().map(|(value, label)| option(value, label, false)).collect();
                let open = panel_form(
                    v,
                    "/compte/organisation/groupes-ordinateurs/ouvrir",
                    &format!(
                        "{id_field}{group}{}{}{}",
                        select(&format!("a-{}", g.id), "a", &v.tr("À qui", "To whom"), &options),
                        rights_picker(v, &v.tr("Ce qu’ils peuvent faire", "What they can do"), &Rights::new([Right::Session])),
                        until_input(v, &format!("fin-{}", g.id), "", None),
                    ),
                    &ui::submit("pr", "", &v.tr("Ouvrir le groupe", "Open the group"), ""),
                );
                let delete = button_form(v, "/compte/organisation/groupes-ordinateurs/supprimer", &format!("{id_field}{group}"), &ui::submit("", "corbeille", &v.tr("Supprimer le groupe", "Delete the group"), ""));
                let body = format!(
                    "<h3>{}</h3>{computers}<h3>{}</h3>{grants}{open}<div class=\"w-fin\">{delete}<p class=\"w-aide\">{}</p></div>",
                    v.tr("Ses ordinateurs", "Its computers"),
                    k(v, "relay.space.computer.whoHasAccess"),
                    v.tr("Les droits donnés sur ce groupe partent avec lui.", "The rights given on this group go with it."),
                );
                panels.push_str(&panel(v, &id, &esc(&g.name), &body, false, back));
                opens(&id, "pt", "", &format!("{}<span class=\"sr\">\u{202F}: {}</span>", k(v, "admin.common.edit"), esc(&g.name)))
            } else {
                String::new()
            };
            ui::row(&ui::pic("displays"), &format!("{} · {}", esc(&g.name), esc(&inside)), &esc(&detail), &act)
        })
        .collect();
    let create = if o.manage {
        let label = v.tr("Créer un groupe d’ordinateurs", "Create a computer group");
        let form = panel_form(
            v,
            "/compte/organisation/groupes-ordinateurs/creer",
            &format!("{id_field}{}", name_input(v, "nom-groupe-ordinateurs", "nom", "", &v.tr("Postes de l’atelier", "Studio workstations"))),
            &ui::submit("pr", "", &k(v, "relay.space.famN.create"), ""),
        );
        panels.push_str(&panel(v, "groupe-ordinateurs", &label, &form, false, back));
        opens("groupe-ordinateurs", "", "plus", &k(v, "relay.space.team.createAGroup"))
    } else {
        String::new()
    };
    let list = if rows.is_empty() { String::new() } else { format!("<ul class=\"w-liste\">{rows}</ul>") };
    format!(
        "{}<p class=\"w-aide\">{}</p>{list}",
        part(&v.tr("Groupes d’ordinateurs", "Computer groups"), &create),
        v.tr("Ce que vous ouvrez au groupe vaut pour chacun de ses ordinateurs, présents et à venir.", "What you open to the group applies to each of its computers, present and future."),
    )
}

fn computers_tab(v: &View<'_>, o: &OrgView, back: &str, panels: &mut String) -> String {
    let rows: String = o
        .computers
        .iter()
        .map(|c| {
            let mut act = String::new();
            if let Some(right) = c.web {
                act.push_str(&web_button(v, &c.id, &c.name, right, "pt"));
            }
            if !c.id.is_empty() {
                if c.admin && c.online {
                    act.push_str(&ui::link(&admin_href(v, &c.id), "nu pt", "", &format!("{}<span class=\"sr\">\u{202F}: {}</span>", k(v, "admin.features.cpt.adminC"), esc(&c.name))));
                }
                if o.manage {
                    let (href, label) = if c.closed {
                        (format!("{}&amp;qui=1", computer_href(v, &c.id)), k(v, "relay.space.team.giveAccess"))
                    } else {
                        (computer_href(v, &c.id), k(v, "relay.space.computer.whoHasAccess"))
                    };
                    act.push_str(&ui::link(&href, "pt", "", &format!("{label}<span class=\"sr\">\u{202F}: {}</span>", esc(&c.name))));
                } else {
                    act.push_str(&ui::link(&computer_href(v, &c.id), "pt", "", &format!("{}<span class=\"sr\">\u{202F}: {}</span>", v.tr("Voir", "View"), esc(&c.name))));
                }
            }
            let state = format!("<span class=\"sr\"> · {}</span>", k(v, if c.online { "admin.features.etat.libre" } else { "admin.features.etat.eteint" }));
            ui::row(ui::block(c.online), &format!("{}{state}", esc(&c.name)), &esc(&c.access), &act)
        })
        .collect();
    let list = if rows.is_empty() {
        format!(
            "<p class=\"w-aide\">{}</p>",
            match v.lang {
                Lang::Fr => t(v.lang, &format!("Aucun ordinateur pour l’instant. Pour en rattacher un, ouvrez Admin sur l’ordinateur, puis Accès, et choisissez {} comme propriétaire.", kind_the(v.lang, o.kind)), ""),
                Lang::En => format!("No computers yet. To attach one, open Admin on the computer, then Access, and choose {} as the owner.", kind_the(v.lang, o.kind)),
            }
        )
    } else {
        format!("<ul class=\"w-liste blocs\">{rows}</ul>")
    };
    format!("{}{list}{}", part(&k(v, TAB_NAMES[2]), ""), station_groups_part(v, o, back, panels))
}

pub fn org(v: &View<'_>, o: &OrgView, notice: Option<Notice>) -> String {
    let word = match o.tab {
        Tab::Groups => "groupes",
        Tab::Computers => "ordinateurs",
        Tab::Log => "journal",
        _ => "membres",
    };
    let back = format!("/compte/organisation{}&id={}&vue={word}", v.q(), pct(&o.id));
    let mut panels = String::new();
    let body = match o.tab {
        Tab::Groups => groups_tab(v, o, &back, &mut panels),
        Tab::Computers => computers_tab(v, o, &back, &mut panels),
        Tab::Log => format!("{}{}", part(&k(v, TAB_NAMES[3]), ""), log_html(v, &o.log, o.kind, o.now)),
        _ => members_tab(v, o, &back, &mut panels),
    };
    let warn = if o.needs_2fa {
        nudge(
            &match v.lang {
                Lang::Fr => t(v.lang, &format!("Pour gérer {}, protégez votre compte.", kind_the(v.lang, o.kind)), ""),
                Lang::En => format!("To manage {}, protect your account.", kind_the(v.lang, o.kind)),
            },
            &format!("/compte/proteger{}", v.q()),
            &k(v, "relay.space.tour.protectYourAccount"),
        )
    } else {
        String::new()
    };
    let page = format!("{}{}<div class=\"w-col\">{warn}{body}</div>", org_top(v, &o.id, &o.name, o.kind, o.role, o.manage, o.tab), notice_top(v.lang, &notice));
    let here = format!("/compte/organisation?id={}&vue={word}", pct(&o.id));
    frame(v, &o.shell, Here::Families, &esc(&o.name), &here, &page, &panels)
}

// --- Déployer (équipes) --------------------------------------------------------------------

/// La page « Déployer ».
#[derive(Debug, Clone)]
pub struct DeployView {
    pub id: String,
    pub name: String,
    pub role: Role,
    /// Les jetons et leurs Stations enrôlées `(nom, quand)`.
    pub tokens: Vec<(EnrollToken, Vec<(String, i64)>)>,
    pub groups: Vec<(i64, String)>,
    /// Les groupes d'ordinateurs (« Ranger dans le groupe »).
    pub station_groups: Vec<(i64, String)>,
    /// Le jeton tout juste créé, montré une seule fois, et qui pourra ouvrir ces ordinateurs.
    pub new_token: Option<(String, String)>,
    /// La ligne de commande de l'installateur, sans son jeton (`… /enroll={token}`).
    pub command: String,
    pub now: i64,
    pub shell: Shell,
}

/// Qui pourra ouvrir les ordinateurs d'un jeton, en mots.
pub fn token_who(lang: Lang, tk: &EnrollToken) -> String {
    match (&tk.group_name, tk.whole_org && !tk.rights.is_empty()) {
        (Some(g), _) if !tk.rights.is_empty() => t(lang, &format!("Le groupe {g}"), &format!("The {g} group")),
        (_, true) => t(lang, "Toute l’équipe", "The whole team"),
        _ => crate::textes::text(lang, "relay.space.team.ownersAndAdministratorsOnly").to_string(),
    }
}

pub fn deploy(v: &View<'_>, d: &DeployView, notice: Option<Notice>) -> String {
    let id_field = hidden("id", &d.id);
    let back = format!("/compte/organisation/deployer{}&id={}", v.q(), pct(&d.id));
    let mut panels = String::new();
    let fresh = match &d.new_token {
        Some((token, who)) => format!(
            "<div class=\"w-jeton\" role=\"status\"><p><b>{}</b></p><pre class=\"w-code\" tabindex=\"0\">{}</pre><p class=\"w-aide\">{}</p><pre class=\"w-code\" tabindex=\"0\">{}</pre><p class=\"w-aide\">{} <b>{}</b></p>{}</div>",
            k(v, "relay.space.deploy.tokenCreatedCopyItNow"),
            esc(token),
            k(v, "relay.space.deploy.installationWithoutAWindowOn"),
            esc(&d.command.replace("{token}", token)),
            k(v, "relay.space.deploy.whoWillBeAbleTo"),
            esc(who),
            copy_button(v, token),
        ),
        None => String::new(),
    };
    let rows: String = d
        .tokens
        .iter()
        .map(|(tk, stations)| {
            let refusal = tk.refusal(d.now);
            let mut parts = Vec::new();
            match refusal {
                Some("revoked") => parts.push(v.tr("annulé", "cancelled")),
                Some("expired") => parts.push(v.tr("expiré", "expired")),
                _ => {
                    parts.push(match v.lang {
                        Lang::Fr => t(v.lang, &format!("{} sur {} utilisés", tk.used, tk.max_stations), ""),
                        Lang::En => format!("{} of {} used", tk.used, tk.max_stations),
                    });
                    parts.push(match v.lang {
                        Lang::Fr => t(v.lang, &format!("expire le {}", day_words(v.lang, tk.expires_at - 1, d.now)), ""),
                        Lang::En => format!("expires on {}", day_words(v.lang, tk.expires_at - 1, d.now)),
                    });
                }
            }
            let mut more = Vec::new();
            if refusal.is_none() && !tk.hint.is_empty() {
                more.push(format!("{}…", tk.hint));
            }
            if refusal.is_none() && (tk.group_name.is_some() || tk.whole_org) && !tk.rights.is_empty() {
                more.push(t(v.lang, &format!("{} : {}", token_who(v.lang, tk), rights_phrase(v.lang, &tk.rights, false)), &format!("{}: {}", token_who(v.lang, tk), rights_phrase(v.lang, &tk.rights, false))));
            }
            if let Some(g) = &tk.sgroup_name {
                more.push(t(v.lang, &format!("rangés dans {g}"), &format!("filed in {g}")));
            }
            if !stations.is_empty() {
                more.push(stations.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
            }
            let more = if more.is_empty() { String::new() } else { format!("<small>{}</small>", esc(&more.join(" · "))) };
            let act = if refusal.is_none() {
                let id = format!("jeton-{}", tk.id);
                let label = k(v, "relay.space.deploy.cancelTheToken");
                let text = v.tr(
                    "Il ne pourra plus rattacher d’ordinateur. Ceux qu’il a déjà rattachés restent dans l’équipe, ouverts comme aujourd’hui.",
                    "It won’t be able to attach computers anymore. Those it has already attached stay in the team, open as they are today.",
                );
                let form = panel_form(v, "/compte/organisation/jetons/revoquer", &format!("<p class=\"w-aide\">{text}</p>{id_field}{}", hidden("jeton", &tk.id.to_string())), &ui::submit("pr", "", &label, ""));
                panels.push_str(&panel(v, &id, &esc(&tk.name), &form, false, &back));
                opens(&id, "nu pt", "", &format!("{label}<span class=\"sr\">\u{202F}: {}</span>", esc(&tk.name)))
            } else {
                String::new()
            };
            format!("<li>{}<div><b>{}</b><small>{}</small>{more}</div>{act}</li>", ui::pic("lend"), esc(&tk.name), esc(&parts.join(" · ")))
        })
        .collect();
    let list = if rows.is_empty() { String::new() } else { format!("<h2>{}</h2><ul class=\"w-liste\">{rows}</ul>", k(v, "relay.space.deploy.tokens")) };
    // « Qui peut l'ouvrir ? » (docs/comptes.md, « Qui peut ouvrir un ordinateur de la famille ou de l'équipe »).
    let mut who = format!("{}{}", option("", crate::textes::text(v.lang, "relay.space.team.ownersAndAdministratorsOnly"), true), option("org", &v.tr("Toute l’équipe", "The whole team"), false));
    for (id, name) in &d.groups {
        who.push_str(&option(&id.to_string(), &t(v.lang, &format!("Le groupe {name}"), &format!("The {name} group")), false));
    }
    let mut filed = option("", &v.tr("Aucun", "None"), true);
    for (id, name) in &d.station_groups {
        filed.push_str(&option(&id.to_string(), name, false));
    }
    let filed = if d.station_groups.is_empty() { String::new() } else { select("groupe_ordinateurs", "groupe_ordinateurs", &v.tr("Les ranger dans un groupe d’ordinateurs", "File them in a computer group"), &filed) };
    let number = |id: &str, label: &str, max: &str, value: &str| ui::field(&Field { id, name: id, label, kind: "number", attrs: &format!("min=\"1\" max=\"{max}\""), value, ..Field::default() });
    let form = panel_form(
        v,
        "/compte/organisation/jetons/creer",
        &format!(
            "{id_field}{}<div class=\"w-duo\">{}{}</div>{}{}{filed}",
            name_input(v, "nom", "nom", "", &v.tr("Salle de montage", "Editing room")),
            number("nombre", &v.tr("Nombre d’ordinateurs", "Number of computers"), "10000", "10"),
            number("jours", &v.tr("Durée, en jours", "Duration, in days"), "365", "30"),
            select("groupe", "groupe", &k(v, "relay.space.deploy.whoWillBeAbleTo"), &who),
            rights_picker(v, &v.tr("Ce qu’ils peuvent faire", "What they can do"), &Rights::new([Right::Session])),
        ),
        &ui::submit("pr", "", &k(v, "relay.space.deploy.createAToken"), ""),
    );
    panels.push_str(&panel(v, "jeton", &k(v, "relay.space.deploy.createAToken"), &form, false, &back));
    let create = if d.new_token.is_some() { String::new() } else { opens("jeton", "pr", "plus", &k(v, "relay.space.deploy.createAToken")) };
    let page = format!(
        "{}{}<div class=\"w-col\">{}<p class=\"w-aide\">{}</p>{fresh}{list}</div>",
        org_top(v, &d.id, &d.name, Kind::Team, d.role, true, Tab::Deploy),
        notice_top(v.lang, &notice),
        part(&k(v, TAB_NAMES[4]), &create),
        k(v, "relay.space.deploy.toInstallSeveralComputersAt"),
    );
    frame(v, &d.shell, Here::Families, &esc(&d.name), &format!("/compte/organisation/deployer?id={}", pct(&d.id)), &page, &panels)
}

// --- Le tour d'accueil -----------------------------------------------------------------

/// Ce que le tour sait du compte.
#[derive(Debug, Clone, Default)]
pub struct Welcome {
    pub name: String,
    /// Une passkey ou la double authentification.
    pub protected: bool,
    /// De quoi ajouter une passkey (`None` : déjà fait, ou le maximum).
    pub register: Option<Registration>,
    /// Le premier ordinateur à lui, s'il y en a un.
    pub computer: Option<String>,
}

/// `/compte/bienvenue?etape=…` : le tour d'accueil, en quatre étapes plein écran.
pub fn welcome(v: &View<'_>, step: u8, w: &Welcome) -> String {
    let q = v.q();
    let n = step.clamp(0, 3) + 1;
    let go = |s: u8| format!("/compte/bienvenue{q}&amp;etape={}", s - 1);
    // Finir (ou passer) : le tour est vu ; `suite` choisit où l'on va.
    let finish = |class: &str, icon: &str, label: &str, suite: &str| button_form(v, "/compte/bienvenue", &hidden("suite", suite), &ui::submit(class, icon, label, ""));
    let state = |on: bool, words: &str| format!("<p class=\"o-etat\" role=\"status\">{}{words}</p>", ui::dot(if on { "" } else { "veille" }));
    let side = |icons: &[&str]| format!("<span>{}</span>", icons.iter().map(|i| ui::pic(i)).collect::<String>());
    let (picture, title, text, more) = match n {
        1 => (format!("{}{}", ui::block(true), side(&["tv", "phone", "laptop", "tablet"])), "relay.space.tour.yourComputerGoesWithYou", "relay.space.tour.signInOnceInKybernow", String::new()),
        2 => {
            let more = match &w.register {
                _ if w.protected => state(true, &v.tr("Votre compte est protégé", "Your account is protected")),
                Some(r) => format!(
                    "{}{}{}",
                    passkey_add(v, r, &hidden("suite", "bienvenue"), &ui::submit("", "passkey", &k(v, "relay.space.tour.addAPasskey"), "")),
                    passkey_failed(&k(v, "relay.forms.passkey.thePasskeyDidntGoThrough")),
                    passkey_missing(v),
                ),
                None => String::new(),
            };
            // Sans passkey possible, une application de codes : le choix est sur « Protégez votre compte ».
            let more = if w.protected { more } else { format!("{more}<p class=\"w-aide\" data-passkey-none>{}</p>", ui::link(&format!("/compte/double-authentification{q}"), "pt", "code", &h(v.lang, "relay.space.security.codeApp"))) };
            (ui::pic("passkey").replacen("class=\"pic\"", "class=\"pic geant\"", 1), "relay.space.tour.protectYourAccount", "relay.space.tour.aPasskeyReplacesThePassword", more)
        }
        3 => {
            let more = match &w.computer {
                Some(name) => state(true, &match v.lang {
                    Lang::Fr => t(v.lang, &format!("{} est rattaché", esc(name)), ""),
                    Lang::En => format!("{} is attached", esc(name)),
                }),
                None => state(false, &k(v, "relay.space.tour.waitingForYourComputer")),
            };
            (ui::block(w.computer.is_some()).to_string(), "relay.space.tour.linkYourComputer", "relay.space.tour.onTheComputerOpenAdmin", more)
        }
        _ => (
            format!("{}<span>{}</span>", ui::block(true), ["Inès", "Léa", "Hugo"].map(ui::initial).concat()),
            "relay.space.tour.openItToThePeople",
            "relay.space.tour.aFamilyOrATeam",
            finish("", "teams", &k(v, "relay.space.tour.createAFamilyOrA"), "creer"),
        ),
    };
    let next = if n < 4 { ui::link(&go(n + 1), "pr gr", "", &k(v, "relay.space.tour.next")) } else { finish("pr gr", "", &k(v, "relay.space.tour.viewYourComputers"), "") };
    let previous = if n > 1 { ui::link(&go(n - 1), "nu gr", "", &k(v, "admin.common.back")) } else { String::new() };
    let of = h_with(v.lang, "relay.space.tour.stepOf", &[("n", &n.to_string()), ("m", "4")]);
    let bars: String = (1..=4).map(|i| if i <= n { "<i class=\"la\"></i>" } else { "<i></i>" }).collect();
    let inner = format!(
        "<main class=\"w-page w-tour\"><header>{}{}</header><div class=\"w-tim\" aria-hidden=\"true\">{bars}</div><div class=\"w-tc\"><div class=\"w-ti\" aria-hidden=\"true\">{picture}</div><div><p class=\"d2\">{of}</p><h1>{}</h1><p class=\"i-lead\">{}</p>{more}<div class=\"act\">{next}{previous}</div></div></div></main>{}",
        ui::logo(),
        finish("nu", "", &k(v, "relay.space.tour.skip"), ""),
        k(v, title),
        k(v, text),
        foot(v, &format!("/compte/bienvenue?etape={}", n - 1)),
    );
    // « Cette page avance toute seule » : sans script, elle se relit.
    let refresh = if n == 3 && w.computer.is_none() { "\n<meta http-equiv=\"refresh\" content=\"5\">" } else { "" };
    space_document(v, &k(v, title), refresh, &inner)
}

// --- Ouvrir Admin ------------------------------------------------------------------------

/// Admin à distance : de quoi confirmer l'ouverture (docs/comptes.md, « Admin depuis KyberNow Share »).
pub struct RemoteConfirm<'a> {
    /// Les passkeys du compte (base64url).
    pub passkeys: &'a [String],
    /// Le fournisseur d'identité lié au compte (docs/relais-prive-et-sso.md, 6) : « Confirmer avec {fournisseur} ».
    pub sso: Option<&'a str>,
    /// La connexion chez ce fournisseur vient d'être refaite : « Ouvrir Admin » suffit.
    pub sso_done: bool,
}

/// « Ouvrir Admin de {ordinateur} ? » : Admin s'ouvrira à `host`, sur le réseau ; `remote` : de n'importe
/// où, par le relais, confirmé par une passkey (`Some(passkeys du compte)`, vide : il n'en a pas).
/// `station_key` : l'ordinateur demandera ensuite sa clé d'Admin à distance (de bout en bout, Station 0.11.8).
#[allow(clippy::too_many_arguments)]
pub fn open_admin(v: &View<'_>, computer: &str, account: (&str, &str), host: &str, fields: &[(&str, &str)], remote: Option<&RemoteConfirm<'_>>, station_key: bool) -> String {
    let k = |key: &str| h(v.lang, key);
    let path = "/compte/ouvrir-admin";
    let hidden_fields: String = fields.iter().map(|(name, value)| hidden(name, value)).collect();
    // Rien à confirmer avec : une passkey d'abord.
    if let Some(RemoteConfirm { passkeys: [], sso: None, .. }) = remote {
        let body = format!(
            "<div class=\"act\">{}{}</div>",
            ui::link(&format!("/compte{}#securite", v.q()), "pr gr", "passkey", &k("relay.approve.adminpk.addAPasskey")),
            ui::link(&format!("/compte/ordinateurs{}", v.q()), "gr", "", &v.tr("Annuler", "Cancel")),
        );
        return page90(v, path, &k("relay.approve.adminpk.addAPasskeyFirst"), &k("relay.approve.adminpk.itProtectsOpeningAdminRemotely"), false, &body);
    }
    let mut facts = ui::fact("", &v.tr("Compte KyberNow", "KyberNow account"), &who(account.0, account.1));
    facts.push_str(&ui::fact("", &k("relay.approve.fromWhere"), &format!("{}<span>{}</span>", ui::dot(""), k("relay.approve.theBrowserOnThisDevice"))));
    // Sur le réseau, l'adresse vient de la demande : elle se montre. À distance, c'est toujours celle de cet ordinateur.
    if remote.is_none() {
        facts.push_str(&ui::fact("", &v.tr("Adresse", "Address"), &format!("<span class=\"mono\">{}</span>", esc(host))));
    }
    let cancel = button_form(v, path, &hidden_fields, &ui::submit("gr", "", &v.tr("Annuler", "Cancel"), "annuler"));
    let open = |label: &str| button_form(v, path, &hidden_fields, &ui::submit("pr gr", "", label, "ouvrir"));
    let (top, buttons, missing) = match remote {
        None => (String::new(), open(&v.tr("Ouvrir Admin", "Open Admin")), String::new()),
        Some(RemoteConfirm { sso: Some(p), sso_done: true, .. }) => {
            let done = match v.lang {
                Lang::Fr => t(v.lang, &format!("Connexion confirmée avec {}.", esc(p)), ""),
                Lang::En => format!("Sign-in confirmed with {}.", esc(p)),
            };
            (crate::pages::notice_line(&done, true), open(&v.tr("Ouvrir Admin", "Open Admin")), String::new())
        }
        Some(confirm) => {
            // Le fournisseur d'identité du compte d'abord : une connexion refaite chez lui vaut la passkey.
            let sso = confirm
                .sso
                .map(|p| {
                    let label = match v.lang {
                        Lang::Fr => t(v.lang, &format!("Confirmer avec {}", esc(p)), ""),
                        Lang::En => format!("Confirm with {}", esc(p)),
                    };
                    button_form(v, path, &hidden_fields, &ui::submit("pr gr", "", &label, "sso"))
                })
                .unwrap_or_default();
            if confirm.passkeys.is_empty() {
                (String::new(), sso, String::new())
            } else {
                let class = if sso.is_empty() { "pr gr" } else { "gr" };
                let button = ui::submit(class, "passkey", &k("relay.approve.admin.confirmWithAPasskey"), "");
                let passkey = passkey_button(v, path, confirm.passkeys, &format!("{hidden_fields}{}", hidden("action", "ouvrir")), "", &button);
                (String::new(), format!("{sso}{passkey}"), format!("{}{}", passkey_failed(&k("relay.forms.passkey.thePasskeyDidntGoThrough")), passkey_missing(v)))
            }
        }
    };
    let lead = if station_key {
        k("relay.approve.admin.adminChangesTheComputersSettings")
    } else {
        v.tr("Admin change les réglages de l’ordinateur.", "Admin changes the computer’s settings.")
    };
    let body = format!("{top}<dl class=\"w-fiche\">{facts}</dl><div class=\"act\">{buttons}{cancel}</div>{missing}<p class=\"w-aide\">{}</p>", k("relay.approve.admin.youDidntJustAskTo"));
    page90(v, path, &h_with(v.lang, "relay.approve.admin.openAdminOn", &[("ordinateur", computer)]), &lead, false, &body)
}

/// Sans nommer la page du réglage : « Sécurité » en 0.90, « Hors de chez vous » avant.
fn remote_admin_off(v: &View<'_>, computer: &str) -> String {
    let computer = esc(computer);
    match v.lang {
        Lang::Fr => t(
            v.lang,
            &format!("Admin à distance est coupé sur {computer}. Le lien marche si vous êtes sur le même réseau. Pour l’ouvrir d’ailleurs, allumez-le dans Admin, sur l’ordinateur."),
            "",
        ),
        Lang::En => format!("Remote Admin is off on {computer}. The link works if you are on the same network. To open it from elsewhere, turn it on in Admin, on the computer."),
    }
}

/// Admin à distance est coupé : le lien ne vaut que sur le réseau de l'ordinateur.
pub fn admin_lan_only(v: &View<'_>, computer: &str, lan: Option<&str>) -> String {
    let open = match lan {
        Some(url) => ui::link(&esc(url), "pr gr", "network", &h(v.lang, "relay.approve.adminloc.openOnTheNetwork")),
        None => String::new(),
    };
    let body = format!("<div class=\"act\">{open}{}</div>", ui::link(&format!("/compte/ordinateurs{}", v.q()), "gr", "", &h(v.lang, "admin.common.back")));
    page90(
        v,
        "/compte/admin",
        &h(v.lang, "relay.approve.adminloc.adminOpensOnlyAtHome"),
        &remote_admin_off(v, computer),
        false,
        &body,
    )
}

/// « Ouvrir {ordinateur} dans ce navigateur ? » : une ouverture qui n'a pas commencé ici.
pub fn open_screen_ask(v: &View<'_>, computer: &str, account: (&str, &str), fields: &[(&str, &str)]) -> String {
    let path = "/compte/ouvrir-ecran";
    let hidden_fields: String = fields.iter().map(|(name, value)| hidden(name, value)).collect();
    let facts = ui::fact("", &v.tr("Compte KyberNow", "KyberNow account"), &who(account.0, account.1));
    let button = |class: &str, label: String, action: &str| button_form(v, path, &hidden_fields, &ui::submit(class, "", &label, action));
    let body = format!(
        "<dl class=\"w-fiche\">{facts}</dl><div class=\"act\">{}{}</div><p class=\"w-aide\">{}</p>",
        button("pr gr", v.tr("Ouvrir", "Open"), "ouvrir"),
        button("gr", v.tr("Annuler", "Cancel"), "annuler"),
        v.tr("Vous ne venez pas de demander cela ? Annulez.", "You didn’t just ask for this? Cancel."),
    );
    let name = esc(computer);
    let title = match v.lang {
        Lang::Fr => t(v.lang, &format!("Ouvrir {name} dans ce navigateur ?"), ""),
        Lang::En => format!("Open {name} in this browser?"),
    };
    page90(v, path, &title, &v.tr("L’ordinateur demandera ensuite votre clé.", "The computer will then ask for your key."), false, &body)
}

/// « Ouvrir {ordinateur} dans le navigateur » : depuis une page qui ne peut pas le demander elle-même (la gestion).
pub fn open_screen_page(v: &View<'_>, id: &str, computer: &str, right: Right) -> String {
    let button = button_form(v, "/compte/ecran", &hidden("id", id), &ui::submit("pr gr", "", &web_label(v.lang, right), ""));
    page90(v, &format!("/compte/ecran?id={}", pct(id)), &esc(computer), &v.tr("L’ordinateur demandera ensuite votre clé.", "The computer will then ask for your key."), false, &format!("<div class=\"act\">{button}</div>"))
}

/// Vers Admin, avec le jeton (lien, et rafraîchissement sans script).
pub fn open_admin_go(v: &View<'_>, target: &str) -> String {
    page90_head(
        v,
        "/compte/ouvrir-admin",
        &v.tr("Admin s’ouvre", "Opening Admin"),
        &v.tr("Rien ne se passe ? Ce bouton l’ouvre pendant deux minutes.", "Nothing happening? This button opens it for two minutes."),
        true,
        &ui::link(&esc(target), "pr gr", "", &v.tr("Ouvrir Admin", "Open Admin")),
        &super::refresh_to(target),
    )
}

// --- Un lien d'accès ------------------------------------------------------------------

/// « {nom} vous ouvre {ordinateur} », échappé.
pub fn link_title(lang: Lang, by: &str, computer: &str) -> String {
    h_with(lang, "relay.approve.lien.hasGivenYouAccessTo", &[("personne", by), ("ordinateur", computer)])
}

/// Un lien d'accès, sans être connecté : se connecter ou créer un compte, puis revenir au lien.
pub fn link_sign_in(v: &View<'_>, here: &str, by: &str, computer: &str) -> String {
    let q = v.q();
    let body = format!(
        "<div class=\"act\">{}{}</div>",
        ui::link(&format!("/compte/connexion{q}"), "pr gr", "", &h(v.lang, "relay.forms.connexion.signInToYourAccount")),
        ui::link(&format!("/compte/inscription{q}"), "gr", "", &h(v.lang, "relay.public.create")),
    );
    let lead = v.tr(
        "Connectez-vous, ou créez votre compte : vous reviendrez ici pour accepter.",
        "Sign in, or create your account: you’ll come back here to accept.",
    );
    page90(v, here, &link_title(v.lang, by, computer), &lead, false, &body)
}

/// Ce qu'un droit permet, dit à la personne qui le reçoit : `(picto, titre, texte)`.
fn right_received(v: &View<'_>, r: Right, by: &str) -> (&'static str, String, String) {
    let k = |key: &str| h(v.lang, key);
    match r {
        Right::View => ("oeil", k("relay.space.watch"), v.tr("Voir l’écran, sans rien toucher.", "See the screen, without touching anything.")),
        Right::Session => ("ecran", k("relay.approve.lien.openTheDesktop"), k("relay.approve.lien.useTheComputerAsIf")),
        Right::Share => ("guests", k("relay.approve.lien.joinShares"), h_with(v.lang, "relay.approve.lien.comeInWithoutACode", &[("personne", by)])),
        Right::Lend => ("pad", k("relay.space.borrowToPlay"), v.tr("Jouer aux jeux permis, quand l’ordinateur est libre.", "Play the allowed games, when the computer is free.")),
        Right::Admin => ("reglages", k("relay.space.administer"), k("relay.space.changeItsSettingsInAdmin")),
    }
}

/// Un lien d'accès, connecté : les droits en mots, l'échéance éventuelle, « Accepter ».
#[allow(clippy::too_many_arguments)]
pub fn link_accept(v: &View<'_>, here: &str, by: &str, computer: &str, rights: &Rights, until: Option<i64>, needs_2fa: bool) -> String {
    let lead = match until {
        Some(end) => h_with(v.lang, "relay.approve.lien.hereIsWhatYouWill", &[("date", &crate::pages::long_date(v.lang, end - 43_200))]),
        None => v.tr("Voici ce que vous pourrez y faire.", "Here is what you will be able to do on it."),
    };
    let list: String = rights
        .iter()
        .map(|r| {
            let (icon, title, text) = right_received(v, r, by);
            ui::row(&ui::pic(icon), &title, &text, "")
        })
        .collect();
    let warn = if needs_2fa {
        format!(
            "<p class=\"w-note\">{}</p>",
            v.tr(
                "Administrer ne comptera qu’avec un compte protégé : une passkey, ou une application de codes.",
                "Administer will only count with a protected account: a passkey, or a code app.",
            )
        )
    } else {
        String::new()
    };
    let body = format!(
        "<ul class=\"w-liste\">{list}</ul>{warn}<div class=\"act\">{}{}</div>",
        button_form(v, here, "", &ui::submit("pr gr", "", &h(v.lang, "relay.approve.lien.accept"), "")),
        ui::link(&format!("/compte/ordinateurs{}", v.q()), "gr", "", &h(v.lang, "relay.approve.lien.notNow")),
    );
    page90(v, here, &link_title(v.lang, by, computer), &lead, false, &body)
}

/// Un lien qui ne sert plus : utilisé, échu, annulé, illisible ; `by` : la personne qui l'a créé, si on la connaît.
pub fn link_dead(v: &View<'_>, here: &str, by: Option<&str>, expired: bool) -> String {
    let lead = match by {
        Some(by) if !expired => h_with(v.lang, "relay.approve.lienmort.itHasAlreadyBeenUsed", &[("personne", by)]),
        Some(by) => match v.lang {
            Lang::Fr => t(v.lang, &format!("Il n’est plus valable. Demandez un nouveau lien à {}.", esc(by)), ""),
            Lang::En => format!("It is no longer valid. Ask {} for a new link.", esc(by)),
        },
        None => v.tr("Il est incomplet, ou il n’existe plus. Demandez-en un nouveau à la personne qui vous l’a envoyé.", "It is incomplete, or no longer exists. Ask the person who sent it to you for a new one."),
    };
    let body = ui::link(&format!("/compte/ordinateurs{}", v.q()), "gr", "", &h(v.lang, "relay.space.tour.viewYourComputers"));
    page90(v, here, &h(v.lang, "relay.approve.lienmort.thisLinkNoLongerWorks"), &lead, false, &body)
}

// --- Le journal ------------------------------------------------------------------------

/// Une ligne du journal en mots.
pub fn log_text(lang: Lang, l: &LogLine) -> String {
    let d = |k: &str| {
        let text = l.detail.get(k).and_then(|v| v.as_str()).unwrap_or("");
        // L'adresse de qui n'a pas de compte ne reste que 30 jours (`Store::sweep_invites`).
        if text.is_empty() && matches!(k, "email" | "to") { t(lang, "(adresse effacée)", "(address erased)") } else { text.to_string() }
    };
    let who = if l.actor_name.is_empty() { t(lang, "Quelqu’un", "Someone") } else { l.actor_name.clone() };
    let role = |k: &str| Role::parse(&d(k)).map(|r| role_name(lang, r)).unwrap_or_default();
    let rights = || rights_words(lang, &super::super::people::parse_rights(&d("rights")));
    let fr = |s: String| t(lang, &s, "");
    match (l.kind.as_str(), lang) {
        ("organisation_creee", Lang::Fr) => fr(format!("{who} a créé l’organisation")),
        ("organisation_creee", Lang::En) => format!("{who} created the organization"),
        ("organisation_renommee", Lang::Fr) => fr(format!("{who} a renommé l’organisation en {}", d("name"))),
        ("organisation_renommee", Lang::En) => format!("{who} renamed the organization to {}", d("name")),
        ("membre_invite", Lang::Fr) => fr(format!("{} invité comme {} par {who}", d("email"), role("role"))),
        ("membre_invite", Lang::En) => format!("{} invited as {} by {who}", d("email"), role("role")),
        ("membre_ajoute", Lang::Fr) => fr(format!("{who} a ajouté {} comme {}", d("member"), role("role"))),
        ("membre_ajoute", Lang::En) => format!("{who} added {} as {}", d("member"), role("role")),
        ("role_change", Lang::Fr) => fr(format!("{who} a fait de {} un {}", d("member"), role("role"))),
        ("role_change", Lang::En) => format!("{who} made {} {}", d("member"), role("role")),
        ("membre_retire", Lang::Fr) => fr(format!("{who} a retiré {}", d("member"))),
        ("membre_retire", Lang::En) => format!("{who} removed {}", d("member")),
        ("membre_parti", Lang::Fr) => fr(format!("{who} a quitté l’organisation")),
        ("membre_parti", Lang::En) => format!("{who} left the organization"),
        ("invitation_annulee", Lang::Fr) => fr(format!("{who} a annulé l’invitation de {}", d("email"))),
        ("invitation_annulee", Lang::En) => format!("{who} cancelled the invitation of {}", d("email")),
        ("invitation_renvoyee", Lang::Fr) if !d("station").is_empty() => fr(format!("{who} a renvoyé l’invitation de {} à {}", d("to"), d("station"))),
        ("invitation_renvoyee", Lang::En) if !d("station").is_empty() => format!("{who} resent {}’s invitation to {}", d("to"), d("station")),
        ("invitation_renvoyee", Lang::Fr) => fr(format!("{who} a renvoyé l’invitation de {}", d("email"))),
        ("invitation_renvoyee", Lang::En) => format!("{who} resent the invitation of {}", d("email")),
        ("groupe_cree", Lang::Fr) => fr(format!("{who} a créé le groupe {}", d("group"))),
        ("groupe_cree", Lang::En) => format!("{who} created the group {}", d("group")),
        ("groupe_supprime", Lang::Fr) => fr(format!("{who} a supprimé le groupe {}", d("group"))),
        ("groupe_supprime", Lang::En) => format!("{who} deleted the group {}", d("group")),
        ("groupe_membre_ajoute", Lang::Fr) => fr(format!("{who} a mis {} dans le groupe {}", d("member"), d("group"))),
        ("groupe_membre_ajoute", Lang::En) => format!("{who} put {} in the group {}", d("member"), d("group")),
        ("groupe_membre_retire", Lang::Fr) => fr(format!("{who} a retiré {} du groupe {}", d("member"), d("group"))),
        ("groupe_membre_retire", Lang::En) => format!("{who} took {} out of the group {}", d("member"), d("group")),
        ("droits_donnes", Lang::Fr) => fr(format!("{who} a donné {} à {} sur {}", rights(), d("to"), d("station"))),
        ("droits_donnes", Lang::En) => format!("{who} gave {} to {} on {}", rights(), d("to"), d("station")),
        ("droits_retires", Lang::Fr) => fr(format!("{who} a retiré l’accès de {} à {}", d("to"), d("station"))),
        ("droits_retires", Lang::En) => format!("{who} removed {}’s access to {}", d("to"), d("station")),
        ("station_rattachee", Lang::Fr) => fr(format!("{who} a rattaché {}", d("station"))),
        ("station_rattachee", Lang::En) => format!("{who} attached {}", d("station")),
        ("station_detachee", Lang::Fr) => fr(format!("{who} a détaché {}", d("station"))),
        ("station_detachee", Lang::En) => format!("{who} detached {}", d("station")),
        ("station_detachee_par_admin", Lang::Fr) => fr(format!("{} détachée dans Admin", d("station"))),
        ("station_detachee_par_admin", Lang::En) => format!("{} detached in Admin", d("station")),
        ("station_enrolee", Lang::Fr) if !d("group").is_empty() => fr(format!("{} enrôlée par le jeton {}, rangée dans {}", d("station"), d("token"), d("group"))),
        ("station_enrolee", Lang::En) if !d("group").is_empty() => format!("{} enrolled with the token {}, filed in {}", d("station"), d("token"), d("group")),
        ("station_enrolee", Lang::Fr) => fr(format!("{} enrôlée par le jeton {}", d("station"), d("token"))),
        ("station_enrolee", Lang::En) => format!("{} enrolled with the token {}", d("station"), d("token")),
        ("jeton_cree", Lang::Fr) => fr(format!("{who} a créé le jeton d’enrôlement {}", d("token"))),
        ("jeton_cree", Lang::En) => format!("{who} created the enrollment token {}", d("token")),
        ("jeton_revoque", Lang::Fr) => fr(format!("{who} a révoqué le jeton d’enrôlement {}", d("token"))),
        ("jeton_revoque", Lang::En) => format!("{who} revoked the enrollment token {}", d("token")),
        ("admin_distance", Lang::Fr) => fr(format!("{} a ouvert Admin de {} à distance", if d("who").is_empty() { who.clone() } else { d("who") }, d("station"))),
        ("admin_distance", Lang::En) => format!("{} opened {}’s Admin remotely", if d("who").is_empty() { who.clone() } else { d("who") }, d("station")),
        ("acces", Lang::Fr) => fr(format!("{who} a ouvert {} ({})", d("station"), d("device"))),
        ("acces", Lang::En) => format!("{who} opened {} ({})", d("station"), d("device")),
        ("ecran_ouvert", Lang::Fr) => fr(format!("{who} a ouvert l’écran de {} dans un navigateur ({})", d("station"), d("device"))),
        ("ecran_ouvert", Lang::En) => format!("{who} opened {}’s screen in a browser ({})", d("station"), d("device")),
        ("nouvel_appareil", Lang::Fr) => fr(format!("Nouvel appareil pour {} : {} sur {} · e-mail envoyé aux Administrateurs", d("who"), d("device"), d("station"))),
        ("nouvel_appareil", Lang::En) => format!("New device for {}: {} on {} · email sent to the Administrators", d("who"), d("device"), d("station")),
        ("lien_cree", Lang::Fr) => fr(format!("{who} a créé un lien d’accès à {} ({})", d("station"), rights())),
        ("lien_cree", Lang::En) => format!("{who} created an access link to {} ({})", d("station"), rights()),
        ("lien_utilise", Lang::Fr) => fr(format!("{who} a utilisé un lien d’accès à {} ({})", d("station"), rights())),
        ("lien_utilise", Lang::En) => format!("{who} used an access link to {} ({})", d("station"), rights()),
        ("lien_revoque", Lang::Fr) => fr(format!("{who} a révoqué un lien d’accès à {}", d("station"))),
        ("lien_revoque", Lang::En) => format!("{who} revoked an access link to {}", d("station")),
        ("groupe_ordinateurs_cree", Lang::Fr) => fr(format!("{who} a créé le groupe d’ordinateurs {}", d("group"))),
        ("groupe_ordinateurs_cree", Lang::En) => format!("{who} created the computer group {}", d("group")),
        ("groupe_ordinateurs_supprime", Lang::Fr) => fr(format!("{who} a supprimé le groupe d’ordinateurs {}", d("group"))),
        ("groupe_ordinateurs_supprime", Lang::En) => format!("{who} deleted the computer group {}", d("group")),
        ("groupe_ordinateurs_ajoute", Lang::Fr) => fr(format!("{who} a mis {} dans le groupe d’ordinateurs {}", d("station"), d("group"))),
        ("groupe_ordinateurs_ajoute", Lang::En) => format!("{who} put {} in the computer group {}", d("station"), d("group")),
        ("groupe_ordinateurs_retire", Lang::Fr) => fr(format!("{who} a retiré {} du groupe d’ordinateurs {}", d("station"), d("group"))),
        ("groupe_ordinateurs_retire", Lang::En) => format!("{who} took {} out of the computer group {}", d("station"), d("group")),
        ("groupe_ordinateurs_ouvert", Lang::Fr) => fr(format!("{who} a donné {} à {} sur le groupe d’ordinateurs {}", rights(), d("to"), d("group"))),
        ("groupe_ordinateurs_ouvert", Lang::En) => format!("{who} gave {} to {} on the computer group {}", rights(), d("to"), d("group")),
        ("groupe_ordinateurs_ferme", Lang::Fr) => fr(format!("{who} a retiré l’accès de {} au groupe d’ordinateurs {}", d("to"), d("group"))),
        ("groupe_ordinateurs_ferme", Lang::En) => format!("{who} removed {}’s access to the computer group {}", d("to"), d("group")),
        ("ordinateur_deplace", Lang::Fr) => fr(format!("{who} a déplacé {} de {} vers {}", d("station"), d("from"), d("to"))),
        ("ordinateur_deplace", Lang::En) => format!("{who} moved {} from {} to {}", d("station"), d("from"), d("to")),
        (kind, _) => kind.to_string(),
    }
}

/// L'heure d'une ligne : « 14:32 » aujourd'hui, « 23/11 14:32 » sinon (UTC, comme le journal).
fn when(unix: i64, now: i64) -> String {
    let (_, m, d) = super::civil(unix);
    let hm = format!("{:02}:{:02}", unix.rem_euclid(86_400) / 3600, unix.rem_euclid(3600) / 60);
    if unix.div_euclid(86_400) == now.div_euclid(86_400) { hm } else { format!("{d:02}/{m:02} {hm}") }
}

/// Une ligne du journal, avec les mots de la famille ou de l'équipe.
pub fn log_line(lang: Lang, l: &LogLine, kind: Kind) -> String {
    let text = log_text(lang, l);
    match (lang, kind) {
        (Lang::Fr, Kind::Family) => text.replace("l’organisation", "la famille"),
        (Lang::Fr, Kind::Team) => text.replace("l’organisation", "l’équipe"),
        (Lang::En, Kind::Family) => text.replace("the organization", "the family"),
        (Lang::En, Kind::Team) => text.replace("the organization", "the team"),
    }
}

fn log_html(v: &View<'_>, log: &[LogLine], kind: Kind, now: i64) -> String {
    if log.is_empty() {
        return format!("<p class=\"w-aide\">{}</p>", v.tr("Rien pour l’instant.", "Nothing yet."));
    }
    // Les jours d'avant : la colonne de l'heure porte aussi la date.
    let dated = log.iter().any(|l| l.at.div_euclid(86_400) != now.div_euclid(86_400));
    let rows: String = log
        .iter()
        .map(|l| {
            let from = l.ip.as_deref().map(|ip| format!("<small>{}</small>", esc(&t(v.lang, &format!("Réseau {ip}"), &format!("Network {ip}"))))).unwrap_or_default();
            format!("<li><time datetime=\"{}\">{}</time><span>{}{from}</span></li>", crate::accounts::store::iso(l.at), when(l.at, now), esc(&log_line(v.lang, l, kind)))
        })
        .collect();
    let utc = if dated { format!("<p class=\"w-aide\">{}</p>", v.tr("Les heures sont en temps universel (UTC).", "Times are in universal time (UTC).")) } else { String::new() };
    format!("<ol class=\"w-log{}\">{rows}</ol>{utc}", if dated { " date" } else { "" })
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::json;

    /// La personne des essais : deux étapes faites.
    pub fn shell() -> Shell {
        Shell {
            name: "Ana <b>".into(),
            email: "ana@exemple.org".into(),
            manager: true,
            start: Start { protected: true, attached: true, opened: false, grouped: false, hidden: false },
        }
    }

    /// Toutes les pages de la console, pour les essais de `super::tests` (typographie, rien du dehors, CSRF).
    pub fn all(v: &View<'_>) -> Vec<(&'static str, String)> {
        let link = |id: i64, used_by: Option<&str>, used_at: Option<i64>, revoked_at: Option<i64>, expires: i64| AccessLink {
            id,
            station: "st1".into(),
            hint: format!("kla_ab{id}cd"),
            rights: Rights::new([Right::View, Right::Session]),
            link_expires_at: expires,
            access_expires_at: (id == 1).then_some(1_800_000_000),
            created_by: Some(1),
            created_by_name: "Ana".into(),
            created_at: 1_699_900_000,
            used_by: used_by.map(|_| 2),
            used_by_name: used_by.unwrap_or("").into(),
            used_at,
            revoked_at,
        };
        let card = |id: &str, manage| ComputerCard { id: id.into(), name: "PC du <salon>".into(), online: id == "st1", detail: "De Léa <b>".into(), manage, admin: manage, later: if manage { Later { web: Some(Right::Session), ..Later::default() } } else { Later::default() } };
        let computers_view = ComputersView {
            invites: 1,
            list: vec![card("st1", true), card("st2", false), card("st3", true)],
            total: 3,
            search: String::new(),
            drawn: false,
            shell: shell(),
        };
        let row = |grant, edit, icon, name: &str, detail: String| PersonRow { grant, edit, icon, name: name.into(), detail, rights: Rights::new([Right::Session]), until: Some(1_798_761_600), loss: Loss::default() };
        let people_view = PeopleView {
        confirm: None,
            id: "st1".into(),
            name: "PC du <salon>".into(),
            online: true,
            detail: String::new(),
            rows: vec![
                row(None, Edit::No, "", "Ana <b>", t(v.lang, "Propriétaire : tout", "Owner: everything")),
                row(Some(4), Edit::Person("lea@exemple.fr".into()), "", "Léa", "Ouvrir le bureau".into()),
                row(Some(5), Edit::Invite(1_700_500_000), "lettre", "sam@exemple.fr", invite_state(v.lang, 1_699_000_000, 1_700_000_000)),
                row(Some(6), Edit::Invite(1_690_500_000), "lettre", "hugo@exemple.fr", invite_state(v.lang, 1_690_000_000, 1_700_000_000)),
                row(Some(7), Edit::Target("org_abc".into()), "teams", "Les Lignes Claires", "Regarder".into()),
                row(Some(8), Edit::Target(String::new()), "teams", "Une autre équipe", "Regarder".into()),
                row(None, Edit::No, "guests", "Les Lignes Claires", t(v.lang, "Regarder · par le groupe Postes", "Watch · through the Postes group")),
            ],
            manage: true,
            shared: false,
            can_detach: true,
            my_rights: Rights::new(Right::ALL),
            admin_needs_2fa: false,
            targets: vec![("org_abc".into(), "Les Lignes Claires (toute l’organisation)".into()), ("org_abc:3".into(), "Les Lignes Claires › Graphistes".into())],
            form: ("sam@exemple.fr".into(), Rights::new([Right::Session]), "2026-12-31".into()),
            admin: true,
            links: vec![
                link(1, None, None, None, 1_700_000_000 + 86_400 * 7),
                link(2, Some("Hugo"), Some(1_700_000_100), None, 1_700_000_000 + 86_400),
                link(3, None, None, Some(1_700_000_200), 1_700_000_000 + 86_400),
                link(4, None, None, None, 1_699_000_000),
            ],
            new_link: None,
            link_form: (Rights::new([Right::Session]), 7, String::new()),
            link_open: false,
            known: vec![("Léa Martin".into(), "lea@exemple.fr".into()), (String::new(), "sam@exemple.fr".into())],
            ask_who: None,
            moves: vec![("org_abc".into(), "Les Lignes Claires".into()), ("org_fam".into(), "Famille Martin".into())],
            now: 1_700_000_000,
            shell: shell(),
            web: None,
            no_web: t(v.lang, "Vous n’avez pas encore de clé pour ouvrir cet ordinateur dans un navigateur. Elle s’ajoute dans Admin, sur place.", "You don’t have a key yet to open this computer in a browser. It is added in Admin, on site."),
        };
        let move_view = MoveView {
            id: "st1".into(),
            name: "PC du <salon>".into(),
            dest: "org_abc".into(),
            dest_name: "Les Lignes Claires".into(),
            plan: MovePlan {
                losing: vec!["Famille Martin".into(), "Les Lignes Claires › Graphistes".into()],
                station_groups: vec!["Postes de l’atelier".into()],
                pending_links: 2,
                people: vec!["Léa".into(), "sam@exemple.fr".into()],
            },
            shell: shell(),
        };
        let member = |id: i64, role: Role| Member {
            account: id,
            name: format!("Membre {id}"),
            email: format!("m{id}@exemple.fr"),
            role,
            joined_at: 1_700_000_000,
            two_factor: id != 3,
            groups: vec!["Graphistes".into()],
            mark: if id == 3 { "8IGY".into() } else { String::new() },
        };
        let line = |kind: &str| LogLine {
            actor_name: "Claire".into(),
            kind: kind.into(),
            detail: json!({ "station": "Station de rendu", "device": "iPad", "to": "Graphistes", "rights": "session", "member": "Hugo", "role": "admin", "email": "paul@exemple.fr", "group": "Graphistes", "token": "Postes", "who": "Inès", "name": "LLC" }),
            ip: Some("192.0.2.1".into()),
            at: 1_700_000_000,
        };
        let kinds = [
            "organisation_creee",
            "organisation_renommee",
            "membre_invite",
            "membre_ajoute",
            "role_change",
            "membre_retire",
            "membre_parti",
            "invitation_annulee",
            "invitation_renvoyee",
            "groupe_cree",
            "groupe_supprime",
            "groupe_membre_ajoute",
            "groupe_membre_retire",
            "droits_donnes",
            "droits_retires",
            "station_rattachee",
            "station_detachee",
            "station_detachee_par_admin",
            "station_enrolee",
            "jeton_cree",
            "jeton_revoque",
            "acces",
            "ecran_ouvert",
            "nouvel_appareil",
            "admin_distance",
            "lien_cree",
            "lien_utilise",
            "lien_revoque",
            "groupe_ordinateurs_cree",
            "groupe_ordinateurs_supprime",
            "groupe_ordinateurs_ajoute",
            "groupe_ordinateurs_retire",
            "groupe_ordinateurs_ouvert",
            "groupe_ordinateurs_ferme",
            "ordinateur_deplace",
        ];
        let org_view = |tab: Tab, role: Role, manage: bool| OrgView {
            member_losses: vec![(3, vec!["Sam <b>".into()])],
            id: "org_abc".into(),
            name: "Les Lignes Claires".into(),
            kind: Kind::Team,
            role,
            manage,
            needs_2fa: role.manages() && !manage,
            tab,
            me: 1,
            members: vec![member(1, Role::Owner), member(2, Role::Admin), member(3, Role::Member)],
            invites: vec![
                Invite { id: 9, email: "paul@exemple.fr".into(), role: Role::Member, created_at: 1_700_000_000, sent_at: 1_699_900_000 },
                Invite { id: 10, email: "zoe@exemple.fr".into(), role: Role::Admin, created_at: 1_690_000_000, sent_at: 1_690_000_000 },
            ],
            groups: vec![Group { id: 3, name: "Graphistes".into(), members: vec![(3, "Membre 3".into())] }],
            group_opens: vec![(3, vec!["Station <de rendu>".into()])],
            computers: vec![
                OrgComputer { id: "st3".into(), name: "Station de rendu".into(), online: true, access: t(v.lang, "Ouvert au groupe Graphistes", "Open to the Graphistes group"), closed: false, admin: manage, web: None },
                OrgComputer { id: "st4".into(), name: "Poste <2>".into(), online: false, access: String::new(), closed: true, admin: manage, web: None },
            ],
            station_groups: vec![
                StationGroup {
                    id: 5,
                    name: "Postes de l’atelier".into(),
                    stations: vec![("st3".into(), "Station de rendu".into())],
                    grants: vec![
                        super::super::super::station_groups::GroupGrant {
                            id: 8,
                            sgroup: 5,
                            group_name: "Postes de l’atelier".into(),
                            subject: super::super::super::people::Subject::Org { org: 1, name: "Les Lignes Claires".into() },
                            rights: Rights::new([Right::View]),
                            expires_at: None,
                        },
                        super::super::super::station_groups::GroupGrant {
                            id: 9,
                            sgroup: 5,
                            group_name: "Postes de l’atelier".into(),
                            subject: super::super::super::people::Subject::Group { grp: 3, name: "Graphistes".into(), org_name: "Les Lignes Claires".into() },
                            rights: Rights::new([Right::Session, Right::Lend]),
                            expires_at: Some(1_800_000_000),
                        },
                    ],
                },
                StationGroup { id: 6, name: "Vide".into(), stations: vec![], grants: vec![] },
            ],
            group_targets: vec![("org".into(), "Les Lignes Claires (toute l’équipe)".into()), ("grp:3".into(), "Groupe Graphistes".into()), ("compte:3".into(), "Membre 3".into())],
            log: kinds.iter().map(|k| line(k)).collect(),
            known: vec![("Léa Martin".into(), "lea@exemple.fr".into())],
            now: 1_700_000_000,
            shell: shell(),
        };
        let token = EnrollToken {
            id: 1,
            name: "Postes graphistes".into(),
            hint: "kne_7qm2x".into(),
            max_stations: 10,
            used: 3,
            grp: Some(3),
            group_name: Some("Graphistes".into()),
            whole_org: false,
            rights: Rights::new([Right::Session]),
            created_at: 1_700_000_000,
            expires_at: 1_800_000_000,
            revoked_at: None,
            sgroup: Some(5),
            sgroup_name: Some("Postes de l’atelier".into()),
        };
        let deploy_view = DeployView {
            id: "org_abc".into(),
            name: "Les Lignes Claires".into(),
            role: Role::Owner,
            tokens: vec![(token.clone(), vec![("GRAPH-01".into(), 1_700_000_000)]), (EnrollToken { revoked_at: Some(1), ..token }, vec![])],
            groups: vec![(3, "Graphistes".into())],
            station_groups: vec![(5, "Postes de l’atelier".into())],
            new_token: Some(("kne_abcdefghijklmnopqrstuvwxyz234567".into(), "Le groupe <Graphistes>".into())),
            command: "KyberNow-Station-Setup.exe /quiet /enroll={token} /relay=share.test".into(),
            now: 1_700_000_000,
            shell: shell(),
        };
        let opened = |id: &str, name: &str| Opened { id: id.into(), name: name.into(), words: "ouvrir le bureau".into() };
        let people_all = AllPeopleView {
            rows: vec![
                Granted {
                    loss: Loss { still: vec![Still { id: "st1".into(), computer: "PC du <salon>".into(), how: "par <b>".into(), href: "/compte/organisation?lang=fr&id=org_abc".into() }], others: vec!["Hugo <b>".into()] },
                    key: "compte:2".into(),
                    name: "Léa".into(),
                    icon: "",
                    detail: String::new(),
                    computers: vec![opened("st1", "PC du <salon>"), opened("st2", "Portable")],
                },
                Granted { loss: Loss::default(), key: "adresse:sam@exemple.fr".into(), name: "sam@exemple.fr".into(), icon: "lettre", detail: invite_state(v.lang, 1_700_000_000, 1_700_100_000), computers: vec![opened("st1", "PC du <salon>")] },
            ],
            computers: vec![("st1".into(), "PC du <salon>".into()), ("st2".into(), "Portable".into())],
            shell: shell(),
        };
        let families_view = FamiliesView {
            orgs: vec![OrgCard { id: "org_abc".into(), name: "Les Lignes Claires".into(), kind: Kind::Team, role: Role::Owner, members: 3, computers: 1 }],
            shell: shell(),
        };
        let welcome_view = Welcome {
            name: "Ana".into(),
            protected: false,
            register: Some(Registration { password: false, challenge: "defi".into(), user_id: "dXNlcg".into(), user_name: "ana@exemple.org".into(), display_name: "Ana".into(), exclude: vec![] }),
            computer: None,
        };
        vec![
            ("ordinateurs", computers(v, &computers_view, Some(Notice::StationDetached))),
            ("ordinateurs/vide", computers(v, &ComputersView::default(), None)),
            ("ordinateurs/recherche", computers(v, &ComputersView { list: vec![], search: "zz\"<".into(), ..computers_view.clone() }, None)),
            ("personnes", people(v, &people_view, Some(Notice::PersonAdded))),
            ("personnes/deja", people(v, &people_view, Some(Notice::AccessUpdated("Léa <b>".into())))),
            ("personnes/renvoyee", people(v, &people_view, Some(Notice::InviteResent("sam@exemple.fr".into())))),
            ("personnes/renvoi-trop-tot", people(v, &people_view, Some(Notice::ResentTooSoon))),
            ("personnes/deplace", people(v, &people_view, Some(Notice::Moved("PC du <salon>".into(), "Les Lignes Claires".into())))),
            ("personnes/deplacer-refus", people(v, &people_view, Some(Notice::NotManager("Famille <Martin>".into())))),
            ("deplacer", move_preview(v, &move_view)),
            ("deplacer/rien", move_preview(v, &MoveView { dest: "moi".into(), dest_name: t(v.lang, "vous", "you"), plan: MovePlan::default(), ..move_view.clone() })),
            ("personnes/lien-cree", people(v, &PeopleView { new_link: Some("https://share.test/compte/lien/kla_abcdefghijklmnopqrstuvwxyz234567".into()), ..people_view.clone() }, None)),
            ("personnes/lien-trop", people(v, &PeopleView { link_open: true, link_form: (Rights::new([Right::View]), 30, "2026-12-31".into()), ..people_view.clone() }, Some(Notice::TooManyLinks))),
            ("lien/mort", link_dead(v, "/compte/lien/kla_x", Some("Ana <b>"), false)),
            ("lien/echu", link_dead(v, "/compte/lien/kla_x", Some("Ana <b>"), true)),
            ("lien/illisible", link_dead(v, "/compte/lien/kla_x", None, false)),
            ("lien/connexion", link_sign_in(v, "/compte/lien/kla_x", "Ana <b>", "PC du <salon>")),
            ("lien/accepter", link_accept(v, "/compte/lien/kla_x", "Ana <b>", "PC du <salon>", &Rights::new([Right::View, Right::Admin]), Some(1_800_000_000), true)),
            ("lien/accepter-sans-fin", link_accept(v, "/compte/lien/kla_x", "Ana", "PC", &Rights::new([Right::Session]), None, false)),
            ("organisation/ordinateurs-membre", org(v, &org_view(Tab::Computers, Role::Member, false), None)),
            ("personnes/sans-administrer", people(v, &PeopleView { confirm: Some(Lowered { name: "Léa <b>".into(), email: "lea@exemple.fr".into(), rights: Rights::new([Right::Session]), until: "\"><b>".into(), tz: 0, others: vec!["Hugo <b>".into()] }), ..people_view.clone() }, None)),
            ("personnes/qui-peut-l-ouvrir", people(v, &PeopleView { ask_who: Some(("Famille Martin".into(), Kind::Family)), ..people_view.clone() }, None)),
            ("personnes/sans-gerer", people(v, &PeopleView { manage: false, admin_needs_2fa: true, my_rights: Rights::new([Right::Session]), ..people_view.clone() }, None)),
            ("organisation", org(v, &org_view(Tab::Members, Role::Owner, true), Some(Notice::OrgCreated))),
            ("organisation/membre", org(v, &org_view(Tab::Members, Role::Member, false), None)),
            ("organisation/deja-membre", org(v, &org_view(Tab::Members, Role::Owner, true), Some(Notice::AlreadyMember("Membre 2".into())))),
            ("organisation/sans-2fa", org(v, &org_view(Tab::Members, Role::Admin, false), Some(Notice::NeedTwoFactor))),
            ("organisation/groupes", org(v, &org_view(Tab::Groups, Role::Admin, true), None)),
            ("organisation/ordinateurs", org(v, &org_view(Tab::Computers, Role::Owner, true), None)),
            ("organisation/journal", org(v, &org_view(Tab::Log, Role::Owner, true), None)),
            ("organisation/creer", create_org(v, "", Some(Kind::Team), true, &shell(), None)),
            ("organisation/creer-famille", create_org(v, "", Some(Kind::Family), true, &shell(), None)),
            ("organisation/creer-choix", create_org(v, "", None, true, &shell(), None)),
            ("organisation/creer-sans-2fa", create_org(v, "", Some(Kind::Family), false, &shell(), None)),
            ("organisation/famille", org(v, &OrgView { kind: Kind::Family, ..org_view(Tab::Groups, Role::Owner, true) }, None)),
            ("personnes-toutes", all_people(v, &people_all, Some(Notice::AccessRemoved))),
            ("personnes-toutes/vide", all_people(v, &AllPeopleView { shell: shell(), ..AllPeopleView::default() }, None)),
            ("familles", families(v, &families_view)),
            ("familles/vide", families(v, &FamiliesView { shell: shell(), ..FamiliesView::default() })),
            ("bienvenue/0", welcome(v, 0, &welcome_view)),
            ("bienvenue/1", welcome(v, 1, &welcome_view)),
            ("bienvenue/1-protege", welcome(v, 1, &Welcome { protected: true, register: None, ..welcome_view.clone() })),
            ("bienvenue/2", welcome(v, 2, &welcome_view)),
            ("bienvenue/2-rattache", welcome(v, 2, &Welcome { computer: Some("PC du <salon>".into()), ..welcome_view.clone() })),
            ("bienvenue/3", welcome(v, 3, &welcome_view)),
            ("deployer", deploy(v, &deploy_view, Some(Notice::TokenRevoked))),
            ("ouvrir-admin", open_admin(v, "PC du salon", ("Ana <b>", "ana@exemple.org"), "192.168.1.20:8443", &[("station", "st1"), ("nonce", "n"), ("retour", "x")], None, false)),
            ("ouvrir-ecran", open_screen_ask(v, "PC du salon <b>", ("Ana <b>", "ana@exemple.org"), &[("station", "st1"), ("nonce", "n"), ("retour", "x")])),
            ("ouvrir-admin/distance", open_admin(v, "PC du salon", ("Ana <b>", "ana@exemple.org"), "st1.share.test", &[("station", "st1"), ("nonce", "n"), ("retour", "x")], Some(&RemoteConfirm { passkeys: &["Y3JlZA".to_string()], sso: None, sso_done: false }), true)),
            ("ouvrir-admin/sans-passkey", open_admin(v, "PC du salon", ("Ana <b>", "ana@exemple.org"), "st1.share.test", &[("station", "st1"), ("nonce", "n"), ("retour", "x")], Some(&RemoteConfirm { passkeys: &[], sso: None, sso_done: false }), false)),
            ("ouvrir-admin/sso", open_admin(v, "PC du salon", ("Ana <b>", "ana@exemple.org"), "st1.share.test", &[("station", "st1"), ("nonce", "n"), ("retour", "x")], Some(&RemoteConfirm { passkeys: &[], sso: Some("Hôtel"), sso_done: false }), false)),
            ("ouvrir-admin/sso-confirme", open_admin(v, "PC du salon", ("Ana <b>", "ana@exemple.org"), "st1.share.test", &[("station", "st1"), ("nonce", "n"), ("retour", "x")], Some(&RemoteConfirm { passkeys: &[], sso: Some("Hôtel"), sso_done: true }), false)),
            ("admin-reseau", admin_lan_only(v, "PC du salon", Some("https://192.168.1.20:8443/api/login/kybernow/start"))),
        ]
    }

    #[test]
    fn journal_en_mots() {
        for lang in [Lang::Fr, Lang::En] {
            let text = log_text(lang, &LogLine { actor_name: "Claire".into(), kind: "droits_donnes".into(), detail: json!({ "station": "Station de rendu", "to": "Graphistes", "rights": "session,share" }), ip: None, at: 0 });
            assert!(text.contains("Claire") && text.contains("Graphistes") && text.contains("Station de rendu"), "{text}");
        }
        let fr = log_text(Lang::Fr, &LogLine { actor_name: String::new(), kind: "acces".into(), detail: json!({ "station": "PC", "device": "iPad" }), ip: None, at: 0 });
        assert_eq!(fr, "Quelqu’un a ouvert PC (iPad)");
    }
}

