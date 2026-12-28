//! Les pages du relais, en français ou en anglais selon le navigateur (ou le
//! choix `?lang=` du visiteur). Ton et règles de texte : docs/ton-du-site.md ;
//! textes communs : [`crate::textes`] et docs/link-ui.md. Mise en page : [`crate::ui`] et
//! `assets/relais.css`, d'après les maquettes de la 0.90 (`docs/refonte-0.90/cristal`). Seuls
//! l'accueil et la page d'un journal ont un script, servi par le relais.

use crate::accounts::pages::esc;
use crate::assets;
use crate::ui::{self, Doc, Gate, block, dot, error, gate, h, h_with, link, pic};

/// La langue d'une page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// D'après `Accept-Language` : le français s'il vient avant l'anglais.
    pub fn of(accept: Option<&str>) -> Lang {
        let Some(accept) = accept else { return Lang::En };
        for tag in accept.split(',') {
            let tag = tag.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            if tag.starts_with("fr") {
                return Lang::Fr;
            }
            if tag.starts_with("en") {
                return Lang::En;
            }
        }
        Lang::En
    }

    /// Le choix du visiteur (`?lang=fr` ou `?lang=en`, sans cookie), sinon `Accept-Language`.
    pub fn of_request(query: Option<&str>, accept: Option<&str>) -> Lang {
        match query.and_then(|q| q.split('&').find_map(|kv| kv.strip_prefix("lang="))) {
            Some("fr") => Lang::Fr,
            Some("en") => Lang::En,
            _ => Lang::of(accept),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }
}

/// Un avis au-dessus du formulaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    BadCode,
    Unknown,
    TooMany,
}

/// Espaces fines insécables du français devant : ; ! ? et dans les guillemets.
pub fn fr(s: &str) -> String {
    s.replace(" :", "\u{202F}:")
        .replace(" ;", "\u{202F};")
        .replace(" !", "\u{202F}!")
        .replace(" ?", "\u{202F}?")
        .replace("« ", "«\u{202F}")
        .replace(" »", "\u{202F}»")
}

pub fn t(lang: Lang, fr_text: &str, en: &str) -> String {
    match lang {
        Lang::Fr => fr(fr_text),
        Lang::En => en.to_string(),
    }
}

/// Les adresses du site de KyberNow, dans la langue de la page.
struct Site {
    home: &'static str,
    legal: &'static str,
}

fn site(lang: Lang) -> Site {
    match lang {
        Lang::Fr => Site {
            home: "https://www.kybernow.app/",
            legal: "https://www.kybernow.app/mentions-legales/",
        },
        Lang::En => Site {
            home: "https://www.kybernow.app/en/",
            legal: "https://www.kybernow.app/en/legal/",
        },
    }
}

fn legal_label(lang: Lang) -> String {
    t(lang, "Mentions légales", "Legal notice")
}

fn legal_link(lang: Lang) -> String {
    format!("<a class=\"bt nu\" href=\"{}\" rel=\"noopener\"><span>{}</span></a>", site(lang).legal, legal_label(lang))
}

/// Une page simple, à lire : les textes juridiques.
pub(crate) fn simple(lang: Lang, title: &str, here: &str, body: &str) -> String {
    ui::reading(lang, title, here, &format!("{body}<p class=\"w-liens\">{}</p>", legal_link(lang)))
}

/// Ce que l'accueil propose, d'après les réglages du relais.
#[derive(Debug, Clone, Default)]
pub struct Home {
    /// Le relais tient des comptes : « Vous avez un compte KyberNow ».
    pub accounts: bool,
    /// On peut y créer un compte (le relais envoie des e-mails).
    pub sign_up: bool,
    /// Les fournisseurs d'identité : `(nom, adresse de départ)`.
    pub sso: Vec<(String, String)>,
}

/// L'accueil : la saisie du code pour rejoindre un ordinateur, puis le compte. À côté, des
/// ordinateurs reliés au relais ; la page est publique, elle ne montre rien de vrai.
pub fn home(lang: Lang, notice: Option<Notice>, typed: &str, home: &Home) -> String {
    // Le code refusé reste dans le champ, pour le corriger : des chiffres seulement.
    let typed: String = typed.chars().filter(char::is_ascii_digit).take(6).collect();
    let typed = if typed.is_empty() { typed } else { format!(" value=\"{typed}\"") };
    let k = |key: &str| h(lang, key);
    let q = format!("?lang={}", lang.code());
    let host = ui::host();
    let host = if host.is_empty() { String::new() } else { format!("<span class=\"d2 mono\">{}</span>", esc(&host)) };
    let problem = notice.map(|n| match n {
        Notice::BadCode => k("relay.public.errors.short"),
        Notice::Unknown => k("relay.public.errors.unknown"),
        Notice::TooMany => k("relay.public.errors.tooMany"),
    });
    // Un trait vers chaque ordinateur, à 45° : la coupe des blocs le prolonge.
    let place = format!(
        "<div class=\"r-lieu\" aria-hidden=\"true\"><svg viewBox=\"0 0 700 684\"><path class=\"vif\" pathLength=\"1\" d=\"M350 316L128 94\"/><path class=\"p1-libre\" pathLength=\"1\" d=\"M350 316L572 94\"/><path class=\"vient\" pathLength=\"1\" d=\"M350 316L572 94\"/><path pathLength=\"1\" d=\"M350 316L128 538\"/><path class=\"hors\" pathLength=\"1\" d=\"M350 316L572 538\"/></svg><img src=\"{crystal}\" alt=\"\" class=\"c\" width=\"250\" height=\"250\"><span class=\"p0\">{on}</span><span class=\"p1\">{on}</span><span class=\"p2\">{on}</span><span class=\"p3\">{off}</span></div>",
        crystal = assets::url("cristal.webp"),
        on = block(true),
        off = block(false),
    );
    let cells = "<i></i><i></i><i></i><i class=\"esp\"></i><i></i><i></i><i></i>";
    let account = if home.accounts {
        let sso: String =
            home.sso.iter().map(|(name, href)| link(&esc(href), "nu", "", &h_with(lang, "relay.public.sso", &[("equipe", name)]))).collect();
        let create = if home.sign_up { link(&format!("/compte/inscription{q}"), "nu", "", &k("relay.public.create")) } else { String::new() };
        format!(
            "<section class=\"r-cpt\"><h2>{title}</h2><p>{text}</p><div class=\"act\">{sign_in}{sso}{create}</div></section>",
            title = k("relay.public.accountTitle"),
            text = k("relay.public.accountText"),
            sign_in = link(&format!("/compte/connexion{q}"), "", "", &k("relay.public.signIn")),
        )
    } else {
        String::new()
    };
    let inner = format!(
        "<div class=\"r-public\"><header class=\"a-barre\"><a class=\"a-marq\" href=\"/\">{logo}{host}</a></header>{place}\n<main class=\"r-pub\"><section><h1>{title}</h1><p class=\"i-lead\">{text}</p>\n<p class=\"r-relie\" tabindex=\"-1\" role=\"status\" hidden>{waiting}<b>{connecting}</b></p>\n<form method=\"get\" action=\"/j\"><input type=\"hidden\" name=\"lang\" value=\"{code}\"><label for=\"code\">{label}</label><div class=\"r-saisie{faux}\"><input id=\"code\" name=\"code\" inputmode=\"numeric\" enterkeyhint=\"go\" autocomplete=\"one-time-code\" pattern=\"[0-9 ]*\" maxlength=\"7\"{typed} data-short=\"{short}\" data-late=\"{late}\" aria-describedby=\"r-err\"{invalid} required><span class=\"code\" aria-hidden=\"true\">{cells}</span></div><p id=\"r-err\" class=\"p-err\" aria-live=\"polite\">{problem}</p><button class=\"bt pr gr\" type=\"submit\"><span>{join}</span></button></form>\n<p class=\"d2 r-app\">{app}</p></section>\n{account}</main>\n<footer class=\"r-pied\"><span>{note}</span>{other}<a href=\"{legal_url}\" rel=\"noopener\">{legal}</a><a href=\"/privacy{q}\">{privacy}</a><a href=\"{site}\" rel=\"noopener\">{about}</a></footer></div>",
        logo = ui::logo(),
        title = k("relay.public.title"),
        text = k("relay.public.text"),
        waiting = dot("veille"),
        connecting = t(lang, "Connexion…", "Connecting…"),
        code = lang.code(),
        label = k("relay.public.codeLabel"),
        short = k("relay.public.errors.short"),
        faux = if problem.is_some() { " faux" } else { "" },
        late = t(lang, "L’ordinateur ne s’est pas ouvert. Réessayez.", "The computer didn’t open. Try again."),
        // Après un refus, le curseur revient dans le champ (`ui::document`) ; sinon la page ne fait pas surgir le clavier d'un téléphone.
        invalid = if problem.is_some() { " aria-invalid=\"true\"" } else { "" },
        problem = problem.unwrap_or_default(),
        join = k("relay.public.join"),
        app = k("relay.public.app"),
        note = k("relay.public.privacyNote"),
        other = ui::other_language(lang, "/"),
        privacy = k("relay.public.privacy"),
        legal_url = site(lang).legal,
        legal = legal_label(lang),
        site = site(lang).home,
        about = k("relay.public.about"),
    );
    // Dans `<head>` et sans attendre : les cases du code sont là dès le premier affichage.
    let head = format!("\n<script src=\"{}\"></script>", assets::url("accueil.js"));
    let description = t(lang, "KyberNow Share : votre ordinateur, sur tous vos appareils et ceux de vos proches.", "KyberNow Share: your computer, on all your devices and those of the people close to you.");
    ui::document(lang, Doc { title: &k("relay.public.metaTitle"), description: &description, head: &head }, &inner)
}

/// La Station n'est pas connectée au relais. `retry` : l'adresse demandée ; `home` : l'accueil du
/// relais (l'adresse entière, sur le nom d'une Station).
pub fn offline(lang: Lang, retry: &str, home: &str) -> String {
    unreachable_page(lang, "relay.pages.horsl.thisComputerIsOff", "relay.pages.horsl.itIsOffOrAsleep", retry, home)
}

/// La Station est connectée mais ne répond pas à la requête.
pub fn not_answering(lang: Lang, retry: &str, home: &str) -> String {
    unreachable_page(lang, "relay.pages.muet.theComputerIsntAnswering", "relay.pages.muet.itIsLinkedToThe", retry, home)
}

fn unreachable_page(lang: Lang, title: &str, lead: &str, retry: &str, home: &str) -> String {
    let body = format!(
        "<div class=\"act\">{}{}</div>",
        link(&esc(retry), "pr gr", "", &h(lang, "relay.pages.horsl.tryAgain")),
        link(&esc(home), "gr", "", &h(lang, "relay.pages.horsl.enterAnotherCode")),
    );
    // L'autre langue garde la page demandée, sans sa langue d'avant.
    let (path, query) = retry.split_once('?').unwrap_or((retry, ""));
    let query: Vec<&str> = query.split('&').filter(|p| !p.is_empty() && !p.starts_with("lang=")).collect();
    let here = if query.is_empty() { path.to_string() } else { format!("{path}?{}", query.join("&")) };
    gate(lang, Gate { title_html: &h(lang, title), lead_html: &h(lang, lead), body: &body, home: &esc(home), here: &here, ..Gate::default() })
}

/// Le relais lui-même n'a pas pu répondre (base des comptes, file pleine, corps trop lent).
pub fn relay_busy(lang: Lang, retry: &str) -> String {
    let title = t(lang, "Le relais ne répond pas", "The relay isn’t answering");
    let lead = t(lang, "Rien n’a été changé. Réessayez dans un instant.", "Nothing has been changed. Try again in a moment.");
    let body = format!("<div class=\"act\">{}</div>", link(&esc(retry), "pr gr", "", &h(lang, "relay.pages.horsl.tryAgain")));
    gate(lang, Gate { title_html: &title, lead_html: &lead, body: &body, here: "/", ..Gate::default() })
}

pub fn not_found(lang: Lang) -> String {
    let body = link("/", "pr gr", "", &h(lang, "relay.pages.introuv.enterACode"));
    gate(
        lang,
        Gate {
            title_html: &h(lang, "relay.pages.introuv.thisPageDoesntExist"),
            lead_html: &h(lang, "relay.pages.introuv.theLinkMayBeIncomplete"),
            body: &body,
            here: "/",
            ..Gate::default()
        },
    )
}

/// `/compte…` d'un relais sans comptes : souvent « Un autre relais… » d'une app. Ce relais sert
/// quand même, par Admin ; `back` : le retour vers l'app (`kybernow://compte?erreur=sans_comptes…`).
pub fn no_accounts(lang: Lang, back: Option<&str>) -> String {
    let guide = match lang {
        Lang::Fr => "https://www.kybernow.app/guide/installer-votre-relais/",
        Lang::En => "https://www.kybernow.app/en/guide/install-your-relay/",
    };
    let button = match back {
        Some(b) => link(&esc(b), "pr gr", "", &h(lang, "relay.pages.sanscpt.goBackToKybernowLink")),
        None => link("/", "pr gr", "", &h(lang, "relay.pages.introuv.enterACode")),
    };
    // Depuis une app, la personne n'héberge sans doute pas ce relais : le guide est pour les autres.
    let guide = match back {
        Some(_) => String::new(),
        None => format!("<p class=\"w-liens\"><a class=\"bt nu\" href=\"{guide}\" rel=\"noopener\"><span>{}</span></a></p>", t(lang, "Installer votre relais", "Install your relay")),
    };
    let body = format!("{button}<p class=\"w-aide\">{}</p>{guide}", h(lang, "relay.pages.sanscpt.doYouHostItAccounts"));
    gate(
        lang,
        Gate {
            title_html: &h(lang, "relay.pages.sanscpt.thisRelayHasNoAccounts"),
            lead_html: &h(lang, "relay.pages.sanscpt.itStillCarriesSharesAnd"),
            body: &body,
            on: true,
            here: "/compte",
            ..Gate::default()
        },
    )
}

/// Le jour de la dernière mise à jour de « Ce que ce relais voit et garde » (heure Unix).
const PRIVACY_DATE: i64 = 1_798_416_000;

/// Ce que dit « Ce que ce relais voit et garde ».
#[derive(Debug, Clone, Copy)]
pub struct Privacy<'a> {
    /// Le relais tient des comptes.
    pub accounts: bool,
    /// Qui le tient ; vide : le nom du relais.
    pub operator: &'a str,
    /// L'adresse où écrire, si on la connaît.
    pub contact: &'a str,
    pub date: &'a str,
    /// Les précisions que les maquettes ne montrent pas (journaux déposés, certificats).
    pub details: bool,
}

/// Ce que le relais voit et garde.
pub fn privacy(lang: Lang, accounts: bool) -> String {
    let date = long_date(lang, PRIVACY_DATE);
    privacy_with(lang, Privacy { accounts, operator: &ui::host(), contact: "", date: &date, details: true })
}

pub fn privacy_with(lang: Lang, p: Privacy<'_>) -> String {
    let k = |key: &str| h(lang, key);
    let title = k("relay.pages.privacy.whatThisRelaySeesAnd");
    let updated = h_with(lang, "relay.pages.privacy.runByUpdatedOn", &[("equipe", p.operator), ("date", p.date)]);
    let line = |what: String, how_long: String| format!("<tr><th scope=\"row\">{what}</th><td>{how_long}</td></tr>");
    let mut rows = line(k("relay.pages.privacy.rows.0"), k("relay.pages.privacy.rows.1"));
    if p.accounts {
        rows.push_str(&line(k("relay.pages.privacy.rows2.0"), k("relay.pages.privacy.rows2.1")));
        // Les maquettes écrivent « 30 jours » : le relais garde ce journal douze mois (`store::AUDIT_SECS`).
        rows.push_str(&line(k("relay.pages.privacy.rows3.0"), t(lang, "12 mois", "12 months")));
    }
    rows.push_str(&line(k("relay.pages.privacy.rows4.0"), k("relay.pages.privacy.rows4.1")));
    if p.details {
        rows.push_str(&line(t(lang, "Journal envoyé par une télé", "Log sent by a TV"), t(lang, "1 heure au plus", "1 hour at most")));
    }
    let rights = match (p.accounts, p.contact.is_empty()) {
        (true, false) => h_with(lang, "relay.pages.privacy.youCanDownloadYourData", &[("adresse", p.contact)]),
        (true, true) => t(
            lang,
            "Vous pouvez télécharger vos données ou supprimer votre compte à tout moment, depuis « Compte et sécurité ».",
            "You can download your data or delete your account at any time, from “Account and security”.",
        ),
        (false, _) => t(lang, "Ce relais n’a pas de comptes : il ne garde rien sur vous en dehors de ses journaux.", "This relay has no accounts: apart from its logs, it keeps nothing about you."),
    };
    let details = if p.details {
        format!(
            "<h2>{more}</h2><p>{browser}</p><p>{certificate}</p><p>{log}</p><p>{public}</p>",
            more = t(lang, "En détail", "In detail"),
            browser = t(
                lang,
                "Dans un navigateur, la connexion est chiffrée de bout en bout, jusqu’à l’ordinateur, quand il a KyberNow 0.11.8 ou plus récent. Avec un ordinateur plus ancien, le relais la déchiffre pour la faire suivre, et n’en garde rien.",
                "In a browser, the connection is encrypted end to end, all the way to the computer, when it runs KyberNow 0.11.8 or later. With an older computer, the relay decrypts it to pass it on, and keeps none of it.",
            ),
            certificate = t(
                lang,
                "Pour cela, chaque ordinateur a son propre certificat, inscrit dans des journaux publics (Certificate Transparency). Son identifiant, déjà présent dans ses liens de partage, y figure.",
                "For this, each computer has its own certificate, listed in public logs (Certificate Transparency). Its identifier, already present in its share links, appears there.",
            ),
            log = t(
                lang,
                "Une télé peut déposer ici son journal pour que votre téléphone le reprenne. Il est chiffré sur la télé, avec une clé qui n’existe que dans le QR code : le relais ne peut pas le lire, et l’efface dès que le téléphone l’a repris.",
                "A TV can drop its log here for your phone to pick up. It is encrypted on the TV, with a key that only exists in the QR code: the relay cannot read it, and deletes it as soon as the phone has picked it up.",
            ),
            public = t(
                lang,
                "Le relais public de KyberNow est en France. Vous pouvez aussi installer le vôtre.",
                "The public KyberNow relay is in France. You can also install your own.",
            ),
        )
    } else {
        String::new()
    };
    let terms = if p.details && !p.accounts {
        format!("<p class=\"w-liens\">{}</p>", legal_link(lang))
    } else if p.details {
        format!(
            "<p class=\"w-liens\"><a class=\"bt nu\" href=\"/confidentialite?lang={l}\"><span>{privacy}</span></a><a class=\"bt nu\" href=\"/conditions?lang={l}\"><span>{terms}</span></a>{legal}</p>",
            l = lang.code(),
            legal = legal_link(lang),
            privacy = t(lang, "Politique de confidentialité", "Privacy policy"),
            terms = t(lang, "Conditions d’utilisation", "Terms of use"),
        )
    } else {
        String::new()
    };
    let body = format!(
        "<h1>{title}</h1><p class=\"d2\">{updated}</p><h2>{h1}</h2><p>{p1}</p><h2>{h2}</h2><p>{p2}</p><h2>{h3}</h2><table class=\"w-tab\"><tbody>{rows}</tbody></table><h2>{h4}</h2><p>{rights}</p>{terms}{details}",
        h1 = k("relay.pages.privacy.whatPassesThrough"),
        p1 = k("relay.pages.privacy.thePictureTheSoundAnd"),
        h2 = k("relay.pages.privacy.whatItSees"),
        p2 = k("relay.pages.privacy.theIpAddressesOfBoth"),
        h3 = k("relay.pages.privacy.whatItKeeps"),
        h4 = k("relay.pages.privacy.yourRights"),
    );
    ui::reading(lang, &title, "/privacy", &body)
}

/// « 18 décembre 2026 », `18 December 2026` : le jour (UTC) d'une heure Unix.
pub fn long_date(lang: Lang, unix: i64) -> String {
    let (y, m, d) = crate::accounts::pages::civil(unix);
    let month = month_name(lang, m);
    match lang {
        Lang::Fr => format!("{}\u{A0}{month} {y}", if d == 1 { "1er".to_string() } else { d.to_string() }),
        Lang::En => format!("{d}\u{A0}{month} {y}"),
    }
}

/// Le nom d'un mois, de 1 à 12.
pub fn month_name(lang: Lang, month: i64) -> &'static str {
    const FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    const EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let i = (month.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::Fr => FR[i],
        Lang::En => EN[i],
    }
}

/// Où en est la page d'un journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogState<'a> {
    /// Le script le reprend et le déchiffre.
    Opening,
    /// Le journal est là : l'appareil, et sa ligne (« 1,2 Mo · 2026-11-27 12:00 UTC »).
    Ready { device: &'a str, line: &'a str },
    /// Déjà ouvert, ou plus d'une heure a passé.
    Gone,
}

/// La page d'un journal déposé (docs/relais.md, « Dépôt d'un journal ») : son script
/// (`/assets/journal.js`) lit la clé dans le fragment de l'adresse, reprend le dépôt une fois,
/// le déchiffre et le décompresse dans le navigateur, puis propose « Enregistrer » et « Envoyer ».
/// Les textes sont écrits ici, dans la langue du navigateur ; le script les prend dans les
/// attributs `data-*`.
pub fn journal(lang: Lang) -> String {
    journal_with(lang, LogState::Opening)
}

pub fn journal_with(lang: Lang, state: LogState<'_>) -> String {
    let k = |key: &str| h(lang, key);
    let opening = t(lang, "Ouverture du journal…", "Opening the log…");
    let (title, lead) = match state {
        LogState::Opening => (opening, String::new()),
        LogState::Ready { device, .. } => (h_with(lang, "relay.pages.journal.theLogFrom", &[("appareil", device)]), k("relay.pages.journal.itWasDecryptedHereIn")),
        LogState::Gone => (k("relay.pages.journalE.thisLogIsNoLonger"), k("relay.pages.journalE.itHasAlreadyBeenOpened")),
    };
    let hidden = |on: bool| if on { "" } else { " hidden" };
    let (ready, gone) = (matches!(state, LogState::Ready { .. }), state == LogState::Gone);
    let line = if let LogState::Ready { line, .. } = state { esc(line) } else { String::new() };
    let broken = t(lang, "Ce journal ne s’ouvre pas", "This log can’t be opened");
    let body = format!(
        "<div id=\"kj\" hidden data-lang=\"{code}\" data-title=\"{ready_title}\" data-title-none=\"{ready_none}\" data-lead=\"{ready_lead}\" data-gone=\"{gone_title}\" data-gone-lead=\"{gone_lead}\" data-incomplete=\"{broken}\" data-incomplete-lead=\"{incomplete}\" data-failed=\"{broken}\" data-failed-lead=\"{failed}\"></div><noscript><p class=\"w-note\">{noscript}</p></noscript><p class=\"w-fich\" data-ready{h1}>{book}<b class=\"mono\" id=\"kj-line\">{line}</b></p><div class=\"act\" data-ready{h1}><button id=\"kj-save\" class=\"bt pr gr\" type=\"button\">{save_icon}<span>{save}</span></button><button id=\"kj-share\" class=\"bt gr\" type=\"button\"{share_hidden}><span>{share}</span></button></div><p class=\"w-note\" data-ready{h1}>{once}</p><a class=\"bt gr\" data-error{h2} href=\"{site}\" rel=\"noopener\"><span>{discover}</span></a>",
        code = lang.code(),
        ready_title = k("relay.pages.journal.theLogFrom"),
        ready_none = t(lang, "Le journal de KyberNow Link", "The KyberNow Link log"),
        ready_lead = k("relay.pages.journal.itWasDecryptedHereIn"),
        gone_title = k("relay.pages.journalE.thisLogIsNoLonger"),
        gone_lead = k("relay.pages.journalE.itHasAlreadyBeenOpened"),
        incomplete = t(lang, "Le lien est incomplet : scannez de nouveau le QR code.", "The link is incomplete: scan the QR code again."),
        failed = t(lang, "Envoyez-en un nouveau depuis l’appareil.", "Send a new one from the device."),
        noscript = t(lang, "Le journal se déchiffre dans votre navigateur : autorisez JavaScript sur cette page.", "The log is decrypted in your browser: allow JavaScript on this page."),
        h1 = hidden(ready),
        h2 = hidden(gone),
        book = pic("carnet"),
        save_icon = pic("telecharger"),
        save = k("relay.pages.journal.save"),
        share_hidden = hidden(ready),
        share = k("relay.pages.journal.sendToSomebody"),
        once = k("relay.pages.journal.thisLinkWorksOnlyOnce"),
        site = site(lang).home,
        discover = k("relay.pages.journalE.discoverKybernow"),
    );
    let head = if state == LogState::Opening { format!("\n<script src=\"{}\" defer></script>", assets::url("journal.js")) } else { String::new() };
    gate(lang, Gate { title_html: &title, lead_html: &lead, body: &body, on: !gone, here: "/", head: &head, ..Gate::default() })
}

/// Un avis au-dessus d'un formulaire : une erreur, ou une bonne nouvelle.
pub fn notice_line(html: &str, ok: bool) -> String {
    if html.is_empty() {
        String::new()
    } else if ok {
        format!("<p class=\"w-info\" role=\"status\">{}<span>{html}</span></p>", dot(""))
    } else {
        error(html, "").replacen("class=\"p-err\"", "class=\"p-err w-seul\"", 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le texte d'une page, sans balises.
    fn text_of(html: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in html.chars() {
            match c {
                '<' => in_tag = true,
                '>' => {
                    in_tag = false;
                    out.push(' ');
                }
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        out
    }

    fn offer() -> Home {
        Home { accounts: true, sign_up: true, sso: vec![("Studio <b>".into(), "/compte/sso/0?lang=fr".into())] }
    }

    fn pages(lang: Lang) -> Vec<(&'static str, String)> {
        vec![
            ("home", home(lang, None, "", &offer())),
            ("home/sans-comptes", home(lang, None, "", &Home::default())),
            ("home/bad", home(lang, Some(Notice::BadCode), "", &offer())),
            ("home/unknown", home(lang, Some(Notice::Unknown), "", &offer())),
            ("home/too_many", home(lang, Some(Notice::TooMany), "", &offer())),
            ("offline", offline(lang, "/j/123456?lang=fr", "/")),
            ("not_answering", not_answering(lang, "/link/", "/")),
            ("relay_busy", relay_busy(lang, "/compte")),
            ("not_found", not_found(lang)),
            ("no_accounts", no_accounts(lang, None)),
            ("no_accounts/back", no_accounts(lang, Some("kybernow://compte?erreur=sans_comptes&etat=abc"))),
            ("privacy", privacy(lang, true)),
            ("privacy/sans-comptes", privacy(lang, false)),
        ]
    }

    #[test]
    fn langue_du_navigateur() {
        assert_eq!(Lang::of(Some("fr-FR,fr;q=0.9,en;q=0.8")), Lang::Fr);
        assert_eq!(Lang::of(Some("en-GB,fr;q=0.5")), Lang::En);
        assert_eq!(Lang::of(Some("de-DE,fr;q=0.7")), Lang::Fr);
        assert_eq!(Lang::of(None), Lang::En);
    }

    #[test]
    fn langue_choisie_par_le_visiteur() {
        assert_eq!(Lang::of_request(Some("lang=fr"), Some("en-GB")), Lang::Fr);
        assert_eq!(Lang::of_request(Some("code=123456&lang=en"), Some("fr-FR")), Lang::En);
        assert_eq!(Lang::of_request(Some("lang=de"), Some("fr-FR")), Lang::Fr, "une langue inconnue laisse le navigateur décider");
        assert_eq!(Lang::of_request(None, Some("fr-FR")), Lang::Fr);
        assert_eq!(Lang::of_request(None, None), Lang::En);
    }

    #[test]
    fn typographie_francaise() {
        // Jamais d'espace ordinaire devant : ; ! ? en français, ni de tiret cadratin, ni d'apostrophe droite.
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in pages(lang) {
                let text = text_of(&page);
                if lang == Lang::Fr {
                    for bad in [" :", " ;", " !", " ?", "« ", " »"] {
                        assert!(!text.contains(bad), "{name} : « {bad} » dans le texte");
                    }
                }
                assert!(!page.contains('\u{2014}'), "{name} : tiret cadratin");
                assert!(!text.contains('\''), "{name} : apostrophe droite");
            }
        }
    }

    #[test]
    fn l_accueil() {
        let (fr, en) = (home(Lang::Fr, None, "", &offer()), home(Lang::En, None, "", &offer()));
        assert_eq!(fr.matches("<h1").count(), 1);
        assert!(fr.contains("Rejoindre un ordinateur") && en.contains("Join a computer"));
        assert!(fr.contains(r#"<form method="get" action="/j">"#));
        assert!(fr.contains(r#"name="code""#) && fr.contains(r#"inputmode="numeric""#));
        assert!(fr.contains(r#"name="lang" value="fr""#) && en.contains(r#"name="lang" value="en""#));
        assert!(fr.contains(r#"href="/privacy?lang=fr""#) && fr.contains("/compte/inscription?lang=fr"));
        assert!(fr.contains("Studio &lt;b&gt;") && !fr.contains("Studio <b>"));
        // Sans comptes, rien n'y mène.
        let without = home(Lang::Fr, None, "", &Home::default());
        assert!(!without.contains("/compte"));
        let closed = home(Lang::Fr, None, "", &Home { sign_up: false, ..offer() });
        assert!(closed.contains("/compte/connexion") && !closed.contains("/compte/inscription"));
    }

    #[test]
    fn liens_vers_le_site_dans_la_langue_de_la_page() {
        let (fr, en) = (home(Lang::Fr, None, "", &offer()), home(Lang::En, None, "", &offer()));
        assert!(fr.contains(r#"href="https://www.kybernow.app/""#) && fr.contains("Découvrir KyberNow"));
        assert!(en.contains(r#"href="https://www.kybernow.app/en/""#) && en.contains("Discover KyberNow"));
        assert!(privacy(Lang::Fr, true).contains(r#"href="https://www.kybernow.app/mentions-legales/""#));
        assert!(privacy(Lang::En, true).contains(r#"href="https://www.kybernow.app/en/legal/""#));
        assert!(privacy(Lang::Fr, true).contains(r#"href="/privacy?lang=en""#));
    }

    #[test]
    fn dates_en_mots() {
        assert_eq!(long_date(Lang::Fr, 1_797_552_000), "18\u{A0}décembre 2026");
        assert_eq!(long_date(Lang::En, 1_797_552_000), "18\u{A0}December 2026");
        assert_eq!(long_date(Lang::Fr, 0), "1er\u{A0}janvier 1970");
    }

    #[test]
    fn pas_de_liste_de_plateformes_dans_le_texte() {
        // Message agnostique : « votre ordinateur sur tous vos appareils ».
        for lang in [Lang::Fr, Lang::En] {
            let text = text_of(&home(lang, None, "", &offer()));
            for platform in ["Windows", "macOS", "Android", "Linux", "iPhone", "iPad", "Apple TV", "webOS", "Raspberry", "Steam Deck", "tvOS"] {
                assert!(!text.contains(platform), "{platform} dans le texte de présentation");
            }
        }
    }

    #[test]
    fn rien_qui_suive_ou_qui_charge_du_dehors() {
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in pages(lang) {
                // Un seul script, celui de l'accueil, servi par le relais ; rien en ligne.
                let script = format!("<script src=\"{}\"></script>", assets::url("accueil.js"));
                let page = page.replace(&script, "");
                for bad in ["<script", "<iframe", "style=", "onclick=", "onload=", "<form method=\"post\"", "analytics", "cookie"] {
                    assert!(!page.contains(bad), "{name} : {bad}");
                }
                // Les seules adresses absolues sont des liens vers le site de KyberNow ; tout ce que la page charge vient du relais.
                for part in page.split("src=\"").skip(1).chain(page.split("<link ").skip(1).map(|l| l.split("href=\"").nth(1).unwrap_or(""))) {
                    assert!(part.starts_with('/'), "{name} : ressource hors du relais ({})", &part[..part.len().min(40)]);
                }
                for abs in page.split("https://").skip(1) {
                    assert!(abs.starts_with("www.kybernow.app/"), "{name} : lien vers {}", &abs[..abs.len().min(30)]);
                }
            }
        }
    }

    #[test]
    fn les_fichiers_de_la_page_existent() {
        // Chaque /assets/… cité par une page est servi, avec la version courante.
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in pages(lang) {
                let mut found = 0;
                for part in page.split("/assets/").skip(1) {
                    let file = part.split('?').next().unwrap();
                    assert!(assets::get(file).is_some(), "{name} : /assets/{file} n’est pas servi");
                    assert!(part[file.len()..].starts_with(&format!("?v={}", assets::version())), "{name} : {file} sans version");
                    found += 1;
                }
                assert!(found >= 3, "{name} : feuille de styles, police et logo attendus");
            }
        }
    }

    #[test]
    fn mots_du_site_qu_on_n_ecrit_plus() {
        // docs/ton-du-site.md : les mots creux et les tournures bannies.
        for lang in [Lang::Fr, Lang::En] {
            let text = text_of(&home(lang, None, "", &offer())).to_lowercase();
            for word in ["fluide", "fluidité", "révolutionn", "puissant", "ultime", "seamless", "effortless", "next-gen", "sans compromis", "expérience", "écosystème", "solution"] {
                assert!(!text.contains(word), "« {word} » dans l’accueil");
            }
        }
    }

    #[test]
    fn la_page_d_un_journal() {
        for lang in [Lang::Fr, Lang::En] {
            let page = journal(lang);
            // Un seul script, celui du relais, versionné ; rien en ligne, rien d'ailleurs.
            assert_eq!(page.matches("<script").count(), 1);
            assert!(page.contains(&format!("<script src=\"{}\" defer></script>", assets::url("journal.js"))));
            for bad in ["onclick=", "onload=", "style=", "<iframe", "cookie"] {
                assert!(!page.contains(bad), "{bad}");
            }
            for abs in page.split("https://").skip(1) {
                assert!(abs.starts_with("www.kybernow.app/"), "lien vers {}", &abs[..abs.len().min(30)]);
            }
            for id in ["kj", "kj-line", "kj-share", "kj-save"] {
                assert!(page.contains(&format!("id=\"{id}\"")), "{id}");
            }
            assert_eq!(page.matches(" data-ready hidden").count(), 3, "rien n'est montré avant le script");
            assert!(page.contains(&format!("data-lang=\"{}\"", lang.code())));
        }
        assert!(journal(Lang::Fr).contains("Ce journal n’est plus là") && journal(Lang::En).contains("This log is no longer here"));
        let ready = journal_with(Lang::Fr, LogState::Ready { device: "Télé <b>", line: "1 Ko" });
        assert!(ready.contains("Le journal de Télé &lt;b&gt;") && !ready.contains("data-ready hidden"));
    }

    #[test]
    fn le_champ_du_code_ne_prend_le_curseur_qu_apres_un_refus() {
        assert!(!home(Lang::Fr, None, "", &offer()).contains("autofocus"));
        let again = home(Lang::Fr, Some(Notice::Unknown), "12 34<b>5678", &offer());
        assert!(again.contains("autofocus") && again.contains("value=\"123456\""));
        assert!(home(Lang::En, Some(Notice::BadCode), "", &offer()).contains("The code has six digits."));
    }
}
