//! Les e-mails des comptes (docs/comptes.md, « E-mails ») : en français ou en
//! anglais, en HTML avec une version texte (le même contenu, rendu deux fois).
//! L'envoi passe par SMTP (`[accounts.smtp]`), dans
//! un fil à part : une page n'attend jamais le serveur d'e-mails, et le temps
//! de réponse ne dit pas si un e-mail est parti. Les journaux ne contiennent
//! ni adresse ni jeton.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc;

use anyhow::{Context, Result};
use lettre::message::header::{Header, HeaderName, HeaderValue};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{SmtpTransport, Transport};

use crate::config::SmtpConfig;
use crate::accounts::orgs::{Kind, Role};
use crate::accounts::pages::esc;
use crate::pages::{Lang, t};
use crate::textes::{fill, text};

/// Un e-mail à envoyer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    pub to: String,
    pub subject: String,
    /// La version texte (lue par les essais, pour les liens et les codes).
    pub text: String,
    /// La version HTML, envoyée avec la version texte.
    pub html: String,
}

/// Qui envoie les e-mails : SMTP, ou une boîte en mémoire pour les essais.
pub trait Mailer: Send + Sync {
    /// Met l'e-mail dans la file ; ne bloque pas.
    fn send(&self, mail: Mail);
}

/// Les e-mails gardés en mémoire (essais).
#[derive(Debug, Default)]
pub struct Outbox(pub Mutex<Vec<Mail>>);

impl Mailer for Outbox {
    fn send(&self, mail: Mail) {
        self.0.lock().unwrap().push(mail);
    }
}

/// KYBERNOW_VITRINE : les e-mails écrits dans un dossier au lieu de partir, pour jouer les parcours
/// sur un relais local (`tests/atelier.rs`). Jamais dans une version livrée.
#[cfg(feature = "vitrine")]
pub struct Folder {
    dir: PathBuf,
    next: std::sync::atomic::AtomicUsize,
}

#[cfg(feature = "vitrine")]
impl Folder {
    pub fn from_env() -> Option<Folder> {
        std::env::var_os("KYBERNOW_VITRINE_MAILS").map(|dir| Folder { dir: dir.into(), next: Default::default() })
    }
}

#[cfg(feature = "vitrine")]
impl Mailer for Folder {
    fn send(&self, mail: Mail) {
        let n = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = format!("{n:03}-{}", mail.to);
        let _ = std::fs::write(self.dir.join(format!("{name}.html")), &mail.html);
        let _ = std::fs::write(self.dir.join(format!("{name}.txt")), format!("{}\n\n{}", mail.subject, mail.text));
    }
}

#[cfg(test)]
impl Outbox {
    /// Le dernier e-mail envoyé à cette adresse.
    pub fn last_to(&self, to: &str) -> Option<Mail> {
        self.0.lock().unwrap().iter().rev().find(|m| m.to == to).cloned()
    }

    pub fn count_to(&self, to: &str) -> usize {
        self.0.lock().unwrap().iter().filter(|m| m.to == to).count()
    }
}

/// L'envoi par SMTP, dans son fil ; chaque e-mail ouvre sa connexion (la fonction `pool` de
/// lettre n'est pas prise : sans gravité aux volumes du relais).
pub struct Smtp {
    tx: Mutex<mpsc::Sender<Mail>>,
}

impl Smtp {
    pub fn start(cfg: &SmtpConfig) -> Result<Smtp> {
        let from: Mailbox = cfg.from.parse().with_context(|| "[accounts.smtp] from : adresse illisible".to_string())?;
        let mut builder = if cfg.starttls { SmtpTransport::starttls_relay(&cfg.host) } else { SmtpTransport::relay(&cfg.host) }
            .with_context(|| format!("[accounts.smtp] host : {}", cfg.host))?
            .port(cfg.port);
        if let Some(user) = &cfg.user {
            let password = match &cfg.password_file {
                Some(p) => read_secret(p)?,
                None => String::new(),
            };
            builder = builder.credentials(Credentials::new(user.clone(), password));
        }
        let transport = builder.build();
        // SendGrid réécrit les liens et ajoute un pixel pour suivre les e-mails : coupé pour chacun.
        let sendgrid = cfg.host.ends_with("sendgrid.net");
        let (tx, rx) = mpsc::channel::<Mail>();
        std::thread::Builder::new().name("comptes-smtp".into()).spawn(move || {
            for mail in rx {
                let Ok(to) = mail.to.parse::<Mailbox>() else {
                    tracing::warn!("e-mail non envoyé : adresse illisible");
                    continue;
                };
                let mut builder = lettre::Message::builder().from(from.clone()).to(to).subject(mail.subject);
                if sendgrid {
                    builder = builder.header(NoTracking);
                }
                let message = builder.multipart(MultiPart::alternative_plain_html(mail.text, mail.html));
                let message = match message {
                    Ok(m) => m,
                    Err(_) => {
                        tracing::warn!("e-mail non envoyé : message invalide");
                        continue;
                    }
                };
                if let Err(e) = transport.send(&message) {
                    // Ni l'adresse ni la réponse du serveur (elle peut citer l'adresse) : la sorte d'erreur seulement.
                    let kind = if e.is_permanent() {
                        "refus définitif"
                    } else if e.is_transient() {
                        "refus passager"
                    } else {
                        "connexion"
                    };
                    let code = e.status().map(|c| c.to_string()).unwrap_or_default();
                    tracing::warn!(erreur = kind, code = %code, "e-mail non envoyé");
                }
            }
        })?;
        Ok(Smtp { tx: Mutex::new(tx) })
    }
}

impl Mailer for Smtp {
    fn send(&self, mail: Mail) {
        let _ = self.tx.lock().unwrap().send(mail);
    }
}

/// `X-SMTPAPI` : pas de suivi des clics ni des ouvertures chez SendGrid.
#[derive(Clone)]
struct NoTracking;

const NO_TRACKING: &str = r#"{"filters":{"clicktrack":{"settings":{"enable":0,"enable_text":false}},"opentrack":{"settings":{"enable":0}}}}"#;

impl Header for NoTracking {
    fn name() -> HeaderName {
        HeaderName::new_from_ascii_str("X-SMTPAPI")
    }

    fn parse(_: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(NoTracking)
    }

    fn display(&self) -> HeaderValue {
        HeaderValue::new(Self::name(), NO_TRACKING.to_string())
    }
}

fn read_secret(path: &PathBuf) -> Result<String> {
    let text = std::fs::read_to_string(path).with_context(|| format!("[accounts.smtp] password_file : {}", path.display()))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_string())
}

/// Ce qui protège encore un compte dont le mot de passe vient d'être refait par e-mail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// Une application de codes : la connexion la demande.
    Codes,
    /// Une passkey d'avant, attendue avant de gérer une équipe.
    Passkey,
    /// De même, mais toutes ses passkeys étaient récentes et sont retirées : seul le gestionnaire du
    /// relais rend la gestion.
    Person,
}

/// Ce que dit un e-mail. `when` : le moment, en mots ([`moment`]).
#[derive(Debug, Clone, Copy)]
pub enum Message<'a> {
    /// Vérifier l'adresse : le code et le lien (24 h).
    Verify { code: &'a str, link: &'a str },
    /// Mot de passe oublié : le lien (1 h).
    Reset { link: &'a str },
    /// Quelqu'un a voulu créer un compte avec une adresse déjà prise.
    SignupTaken { sign_in: &'a str, forgot: &'a str },
    /// L'application de codes a été allumée (`true`) ou coupée.
    TotpChanged { on: bool, when: &'a str, from: &'a str, account: &'a str, forgot: &'a str },
    /// L'application de codes a été retirée par le gestionnaire du relais, à la demande de la personne.
    CodesRemoved { when: &'a str, account: &'a str, forgot: &'a str },
    /// Le gestionnaire du relais a vérifié qui est la personne : elle gère de nouveau ses équipes sans sa
    /// passkey d'avant.
    PersonAccepted { when: &'a str, account: &'a str, forgot: &'a str },
    /// Le mot de passe a changé ; `after` : ce qui protège encore le compte.
    PasswordChanged { when: &'a str, from: &'a str, account: &'a str, forgot: &'a str, after: After },
    /// Un appareil ouvre pour la première fois un ordinateur du compte
    /// (garde-fou 4, « Avis à chaque nouvel appareil ») ; `link` : la page des appareils, ou de l'ordinateur.
    /// Lot 4 : `person`, l'appareil d'une personne ajoutée (son nom), pas du propriétaire.
    NewDevice { device: &'a str, computer: &'a str, person: Option<&'a str>, when: &'a str, link: &'a str },
    /// Lot 4 : quelqu'un vous ouvre un ordinateur ; `rights` : les droits en mots ; `until` : le dernier jour ;
    /// `from` : l'adresse de qui l'ouvre ; `link` : la console (avec un compte) ou l'inscription (sans compte).
    /// `has_account` : la personne a un compte ; `pending` : elle doit accepter l'invitation dans son compte (REL-11).
    ComputerShared { by: &'a str, from: &'a str, computer: &'a str, rights: &'a str, until: Option<&'a str>, has_account: bool, pending: bool, link: &'a str },
    /// Lot 5 : invitation dans une famille ou une équipe.
    OrgInvite { by: &'a str, from: &'a str, org: &'a str, kind: Kind, role: Role, has_account: bool, link: &'a str },
    /// Une passkey a été ajoutée (lot 1b).
    PasskeyAdded { name: &'a str, when: &'a str, account: &'a str, forgot: &'a str },
    /// Le compte a été supprimé (lot 1b).
    AccountDeleted,
    /// Admin d'un ordinateur ouvert à distance (« Admin depuis KyberNow Share »).
    /// `manager` : le destinataire gère la famille ou l'équipe propriétaire (sinon : il en est le propriétaire) (REL-41).
    AdminOpened { by: &'a str, computer: &'a str, when: &'a str, manager: bool, link: &'a str },
}

/// Le code « 123 456 », plus facile à lire : pour l'objet seulement. Dans l'e-mail, un double-clic
/// doit prendre le code entier, donc jamais d'espace (voir [`code_html`]).
fn spaced_code(code: &str) -> String {
    if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.to_string() }
}

/// Le code en deux groupes que seul un écart sépare : copié ou affiché sans styles, c'est « 123456 ».
fn code_html(code: &str) -> String {
    if code.len() == 6 {
        format!("<span>{}</span><span style=\"padding-left:.64em;\">{}</span>", esc(&code[..3]), esc(&code[3..]))
    } else {
        esc(code)
    }
}

/// « 28 décembre 2026 à 14:32 (UTC) » : le relais ne connaît pas l'heure de la personne.
pub fn moment(lang: Lang, unix: i64) -> String {
    let time = format!("{:02}:{:02}", unix.rem_euclid(86_400) / 3600, unix.rem_euclid(3600) / 60);
    let day = crate::pages::long_date(lang, unix);
    t(lang, &format!("{day} à {time} (UTC)"), &format!("{day} at {time} (UTC)"))
}

/// Ce que dit un e-mail, avant sa mise en forme : les mêmes morceaux donnent les deux versions.
/// Tout y est du texte, échappé à la mise en forme.
#[derive(Default)]
struct Body {
    subject: String,
    heading: String,
    /// Sans nom de personne à saluer (elle n'a pas de compte).
    stranger: bool,
    text: String,
    /// Le code à six chiffres, en grand.
    code: Option<String>,
    /// Le détail en encadré : une étiquette, la ligne principale, une ligne de plus.
    detail: Option<(String, String, String)>,
    /// Le bouton de l'action ; en texte, l'étiquette puis le lien.
    button: Option<(String, String)>,
    /// Un lien secondaire, sous le bouton.
    link: Option<(String, String)>,
    /// La note séparée ; « *Ce n'était pas vous ?* » : en gras.
    note: String,
    /// L'adresse des mots « Mot de passe oublié » de la note ; en texte, sous elle.
    note_link: Option<String>,
    /// Pourquoi cet e-mail arrive (pied de l'e-mail).
    reason: String,
}

/// Compose un e-mail dans la langue du compte ; `name` : la personne à saluer (vide : « Bonjour, ») ;
/// `site` : l'adresse publique du relais (symbole et liens du pied de l'e-mail).
pub fn compose(site: &str, to: &str, name: &str, lang: Lang, message: Message<'_>) -> Mail {
    let body = content(lang, message);
    let name = if body.stranger { String::new() } else { unlinked(name.trim()) };
    let name = name.as_str();
    let hello = if name.is_empty() { text(lang, "relay.mail.computer.hello").to_string() } else { fill(text(lang, "relay.mail.hello"), &[("personne", name)]) };
    Mail { to: to.to_string(), text: text_of(lang, &hello, &body), html: html_of(site, lang, &hello, &body), subject: body.subject }
}

/// Un nom choisi par quelqu'un, écrit dans un e-mail : une messagerie n'en fait pas un lien. Une espace
/// sans largeur coupe ce qui ressemble à une adresse ; « PC 2.5 » ne change pas.
fn unlinked(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        let next = chars.peek().copied();
        if (c == '.' && next.is_some_and(char::is_alphabetic)) || (matches!(c, ':' | '@') && next.is_some_and(|n| !n.is_whitespace())) {
            out.push('\u{200B}');
        }
    }
    out
}

fn content(lang: Lang, message: Message<'_>) -> Body {
    let tr = |f: &str, e: &str| t(lang, f, e);
    let k = |key: &str| text(lang, key).to_string();
    let kw = |key: &str, vars: &[(&str, &str)]| fill(text(lang, key), vars);
    let to = |url: &str| url.to_string();
    // Un navigateur inconnu : pas de ligne.
    let from_browser = |from: &str| if from.is_empty() { String::new() } else { kw("relay.mail.security.durations.2", &[("navigateur", &from.replacen(", ", &tr(" sur ", " on "), 1))]) };
    let someone = |by: &str| if by.is_empty() { tr("quelqu’un", "someone") } else { by.to_string() };
    match message {
        Message::Verify { code, link } => Body {
            subject: kw("relay.mail.verif.yourKybernowCode", &[("code", &spaced_code(code))]),
            heading: k("relay.mail.verif.verifyYourAddress"),
            text: k("relay.mail.verif.enterThisCodeInThe"),
            code: Some(code.to_string()),
            button: Some((k("relay.mail.verif.verifyMyAddress"), to(link))),
            note: k("relay.mail.verif.youDidntCreateAnAccount"),
            reason: k("relay.mail.verif.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::Reset { link } => Body {
            subject: k("relay.mail.password.chooseANewPassword"),
            heading: k("relay.mail.password.chooseANewPassword2"),
            text: k("relay.mail.password.thisLinkStaysValidFor"),
            button: Some((k("relay.mail.password.chooseAPassword"), to(link))),
            note: k("relay.mail.password.youDidntAskForThis"),
            reason: k("relay.mail.password.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::SignupTaken { sign_in, forgot } => Body {
            subject: k("relay.mail.alreadyExists.youAlreadyHaveAKybernow"),
            heading: k("relay.mail.alreadyExists.youAlreadyHaveAnAccount"),
            text: k("relay.mail.alreadyExists.somebodyHasJustTriedTo"),
            button: Some((k("relay.mail.alreadyExists.signInToYourAccount"), to(sign_in))),
            link: Some((k("relay.mail.alreadyExists.forgottenPassword"), to(forgot))),
            note: k("relay.mail.alreadyExists.itWasntYouNothingHas"),
            reason: k("relay.mail.alreadyExists.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::PasswordChanged { when, from, account, forgot, after } => Body {
            subject: k("relay.mail.security.yourAccountPasswordHasChanged"),
            heading: k("relay.mail.security.yourPasswordHasChanged"),
            text: {
                let more = match after {
                    After::Nothing => String::new(),
                    After::Codes => tr(
                        " La connexion demande toujours un code de votre application. Vous ne reconnaissez pas cette application ? Écrivez au gestionnaire de ce relais : il peut la retirer, après avoir vérifié que c’est bien vous.",
                        " Signing in still asks for a code from your app. You don’t recognize this app? Write to the manager of this relay: they can remove it, once they have checked it’s really you.",
                    ),
                    After::Passkey => tr(
                        " Pour gérer vos équipes et vos familles, connectez-vous une fois avec la passkey que vous aviez déjà. Vous ne l’avez plus ? Écrivez au gestionnaire de ce relais, qui vérifiera que c’est bien vous.",
                        " To manage your teams and families, sign in once with the passkey you already had. You no longer have it? Write to the manager of this relay, who will check it’s really you.",
                    ),
                    After::Person => tr(
                        " Votre passkey, ajoutée ces 7 derniers jours, a été retirée. Pour gérer vos équipes et vos familles, écrivez au gestionnaire de ce relais, qui vérifiera que c’est bien vous.",
                        " Your passkey, added in the last 7 days, was removed. To manage your teams and families, write to the manager of this relay, who will check it’s really you.",
                    ),
                };
                format!("{}{more}", k("relay.mail.security.theOtherSessionsOfYour"))
            },
            detail: Some((k("relay.mail.security.durations.0"), when.to_string(), from_browser(from))),
            button: Some((k("relay.mail.security.viewAccountSecurity"), to(account))),
            note: k("relay.mail.security.itWasntYouChooseAnother"),
            note_link: Some(to(forgot)),
            reason: k("relay.mail.security.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::TotpChanged { on, when, from, account, forgot } => Body {
            subject: if on {
                tr("Une application de codes protège votre compte", "A code app protects your account")
            } else {
                tr("L’application de codes de votre compte est coupée", "Your account’s code app is off")
            },
            heading: if on { tr("Application de codes allumée", "Code app turned on") } else { tr("Application de codes coupée", "Code app turned off") },
            text: if on {
                tr(
                    "Votre compte demandera un code de votre téléphone, en plus du mot de passe. Si cette application n’est pas la vôtre, changez de mot de passe, puis écrivez au gestionnaire de ce relais : il peut la retirer, après avoir vérifié que c’est bien vous.",
                    "Your account will ask for a code from your phone, on top of the password. If this app isn’t yours, change your password, then write to the manager of this relay: they can remove it, once they have checked it’s really you.",
                )
            } else {
                tr("Votre compte ne demande plus de code de votre téléphone.", "Your account no longer asks for a code from your phone.")
            },
            detail: Some((k("relay.mail.security.durations.0"), when.to_string(), from_browser(from))),
            button: Some((k("relay.mail.security.viewAccountSecurity"), to(account))),
            // Un nouveau mot de passe ferme aussi les sessions.
            note: k("relay.mail.security.itWasntYouChooseAnother"),
            note_link: Some(to(forgot)),
            reason: k("relay.mail.security.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::CodesRemoved { when, account, forgot } => Body {
            subject: tr("L’application de codes de votre compte est retirée", "Your account’s code app was removed"),
            heading: tr("Application de codes retirée", "Code app removed"),
            text: tr(
                "Le gestionnaire de ce relais l’a retirée, avec ses codes de secours. La connexion ne demande plus de code : ajoutez une application ou une passkey pour protéger de nouveau votre compte. Si vous ne l’avez pas demandé, écrivez-lui.",
                "The manager of this relay removed it, along with its recovery codes. Signing in no longer asks for a code: add an app or a passkey to protect your account again. If you didn’t ask for this, write to them.",
            ),
            detail: Some((k("relay.mail.security.durations.0"), when.to_string(), String::new())),
            button: Some((k("relay.mail.security.viewAccountSecurity"), to(account))),
            note: k("relay.mail.security.itWasntYouChooseAnother"),
            note_link: Some(to(forgot)),
            reason: k("relay.mail.security.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::PersonAccepted { when, account, forgot } => Body {
            subject: tr("Vous gérez de nouveau vos équipes", "You manage your teams again"),
            heading: tr("Votre compte est vérifié", "Your account is checked"),
            text: tr(
                "Le gestionnaire de ce relais a vérifié que c’est bien vous : votre compte gère de nouveau ses équipes et ses familles. Retirez la passkey que vous n’avez plus, et gardez-en une autre. Si vous ne l’avez pas demandé, écrivez-lui.",
                "The manager of this relay checked it’s really you: your account manages its teams and families again. Remove the passkey you no longer have, and keep another one. If you didn’t ask for this, write to them.",
            ),
            detail: Some((k("relay.mail.security.durations.0"), when.to_string(), String::new())),
            button: Some((k("relay.mail.security.viewAccountSecurity"), to(account))),
            note: k("relay.mail.security.itWasntYouChooseAnother"),
            note_link: Some(to(forgot)),
            reason: k("relay.mail.security.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::PasskeyAdded { name, when, account, forgot } => Body {
            subject: tr("Une passkey ajoutée à votre compte", "A passkey added to your account"),
            heading: tr("Nouvelle passkey", "New passkey"),
            text: tr("Elle ouvre votre compte sans mot de passe.", "It opens your account without a password."),
            detail: Some((tr("Passkey", "Passkey"), name.to_string(), when.to_string())),
            button: Some((k("relay.mail.security.viewAccountSecurity"), to(account))),
            // Un nouveau mot de passe efface aussi les passkeys ajoutées ces derniers jours.
            note: k("relay.mail.security.itWasntYouChooseAnother"),
            note_link: Some(to(forgot)),
            reason: k("relay.mail.security.youAreReceivingThisEmail"),
            ..Body::default()
        },
        Message::NewDevice { device, computer, person, when, link } => {
            let (computer, person) = (&unlinked(computer), person.map(unlinked));
            let device = if device.is_empty() { tr("Un appareil sans nom", "An unnamed device") } else { unlinked(device) };
            let body = Body {
                subject: kw("relay.mail.appareil.aNewDeviceIsOpening", &[("ordinateur", computer)]),
                heading: kw("relay.mail.appareil.aNewDeviceHasOpened", &[("ordinateur", computer)]),
                detail: Some((k("relay.mail.appareil.durations.0"), device, when.to_string())),
                reason: k("relay.mail.appareil.youAreReceivingThisEmail"),
                ..Body::default()
            };
            match person {
                None => Body {
                    text: k("relay.mail.appareil.thisIsTheFirstTime"),
                    button: Some((k("relay.mail.appareil.viewYourDevices"), to(link))),
                    note: k("relay.mail.appareil.itWasntYouDisconnectThis"),
                    ..body
                },
                Some(p) => Body {
                    text: tr(&format!("C’est la première fois que {p} l’ouvre depuis cet appareil."), &format!("This is the first time {p} opens it from this device.")),
                    button: Some((k("relay.mail.admin.viewTheComputer"), to(link))),
                    note: tr("*Ce n’est pas normal ?* Retirez son accès, sur la page de l’ordinateur.", "*Not expected?* Remove their access, on the computer’s page."),
                    reason: tr("Vous recevez cet e-mail parce que vous gérez cet ordinateur.", "You are receiving this email because you manage this computer."),
                    ..body
                },
            }
        }
        Message::ComputerShared { by, from, computer, rights, until, has_account, pending, link } => {
            let (by, computer) = (&unlinked(by), &unlinked(computer));
            let title = kw("relay.mail.computer.hasGivenYouAccessTo", &[("personne", by), ("ordinateur", computer)]);
            let until = until.map(|d| kw("relay.mail.computer.durations.2", &[("date", d)])).unwrap_or_default();
            let (text, button) = match (has_account, pending) {
                (true, true) => (tr("Acceptez l’invitation dans votre compte : rien ne vous est ouvert avant.", "Accept the invitation in your account: nothing is opened to you before that."), k("relay.mail.equipe.viewTheInvitation")),
                (true, false) => (
                    tr("L’ordinateur est déjà dans vos apps, connectées à votre compte.", "The computer is already in your apps, signed in to your account."),
                    text(lang, "relay.space.tour.viewYourComputers").to_string(),
                ),
                (false, _) => (k("relay.mail.computer.createYourAccountWithThis"), k("relay.mail.computer.createMyAccount")),
            };
            // Un astérisque dans un nom ne doit pas ouvrir de gras.
            let by = by.replace('*', "");
            let unknown = if has_account {
                tr(&format!("*Vous ne connaissez pas {by} ?* Refusez l’invitation, ou ignorez cet e-mail."), &format!("*You don’t know {by}?* Decline the invitation, or ignore this email."))
            } else {
                kw("relay.mail.computer.youDontKnowIgnoreThis", &[("personne", &by)])
            };
            Body {
                subject: title.clone(),
                heading: title,
                stranger: !has_account,
                text,
                detail: Some((k("relay.mail.computer.durations.0"), rights.to_string(), until)),
                button: Some((button, to(link))),
                note: if has_account && !pending { String::new() } else { unknown },
                reason: kw("relay.mail.computer.youAreReceivingThisEmail", &[("adresse", from)]),
                ..Body::default()
            }
        }
        Message::OrgInvite { by, from, org, kind, role, has_account, link } => {
            let (by, org) = (&unlinked(by), &unlinked(org));
            let title = kw("relay.mail.equipe.isInvitingYouTo", &[("personne", by), ("equipe", org)]);
            let family = kind == Kind::Family;
            let does = match role {
                Role::Owner => tr("Peut tout faire, y compris nommer d’autres propriétaires", "Can do everything, including naming other owners"),
                Role::Admin => tr("Gère les membres, les groupes et les ordinateurs", "Manages the members, the groups and the computers"),
                Role::Member if family => tr("Ouvre les ordinateurs que la famille vous donne", "Opens the computers the family gives you"),
                Role::Member => k("relay.mail.equipe.durations.2"),
            };
            Body {
                subject: title.clone(),
                heading: title,
                stranger: !has_account,
                text: match (has_account, family) {
                    (true, false) => k("relay.mail.equipe.youWillBeAMember"),
                    (true, true) => tr("Vous serez membre de la famille après avoir accepté.", "You will be a member of the family once you have accepted."),
                    (false, _) => tr("Créez votre compte avec cette adresse : vous serez membre dès qu’elle sera vérifiée.", "Create your account with this address: you’ll be a member as soon as it is verified."),
                },
                detail: Some((k("relay.mail.equipe.durations.0"), super::pages::console::role_name(lang, role), does)),
                button: Some((if has_account { k("relay.mail.equipe.viewTheInvitation") } else { k("relay.mail.computer.createMyAccount") }, to(link))),
                note: if has_account { k("relay.mail.equipe.youWerentExpectingThisDecline") } else { kw("relay.mail.computer.youDontKnowIgnoreThis", &[("personne", &by.replace('*', ""))]) },
                reason: kw("relay.mail.equipe.youAreReceivingThisEmail", &[("adresse", from)]),
                ..Body::default()
            }
        }
        Message::AdminOpened { by, computer, when, manager, link } => {
            let (by, computer) = (&unlinked(by), &unlinked(computer));
            Body {
            subject: kw("relay.mail.admin.adminOnOpenedRemotely", &[("ordinateur", computer)]),
            heading: k("relay.mail.admin.adminWasOpenedRemotely"),
            text: if manager {
                tr("Quelqu’un qui a le droit Administrer vient d’ouvrir les réglages d’un ordinateur que vous gérez.", "Somebody with the Administer right has just opened the settings of a computer you manage.")
            } else {
                k("relay.mail.admin.somebodyWithTheAdministerRight")
            },
            detail: Some((k("relay.mail.admin.durations.0"), kw("relay.mail.admin.durations.1", &[("ordinateur", computer), ("personne", &someone(by))]), when.to_string())),
            button: Some((k("relay.mail.admin.viewTheComputer"), to(link))),
            // Sans nommer la page du réglage : « Sécurité » en 0.90, « Hors de chez vous » avant.
            note: tr(
                "*Ce n’est pas normal ?* Coupez « Admin à distance » dans Admin, sur l’ordinateur.",
                "*That isn’t right?* Turn off “Remote Admin” in Admin, on the computer, to stop this from happening again.",
            ),
            reason: if manager {
                tr("Vous recevez cet e-mail parce que vous gérez la famille ou l’équipe de cet ordinateur.", "You are receiving this email because you manage this computer’s family or team.")
            } else {
                k("relay.mail.admin.youAreReceivingThisEmail")
            },
            ..Body::default()
        }}
        Message::AccountDeleted => Body {
            subject: k("relay.mail.deleteAccount.yourKybernowAccountHasBeen"),
            heading: k("relay.mail.deleteAccount.yourAccountHasBeenDeleted"),
            text: k("relay.mail.deleteAccount.itsPasskeysSessionsAndDevices"),
            note: match crate::ui::host() {
                host if host.is_empty() => tr("*Ce n’était pas vous ?* Écrivez tout de suite à la personne qui tient ce relais.", "*It wasn’t you?* Write straight away to the person who runs this relay."),
                host => tr(
                    &format!("*Ce n’était pas vous ?* Écrivez tout de suite à la personne qui tient {host}."),
                    &format!("*It wasn’t you?* Write straight away to the person who runs {host}."),
                ),
            },
            reason: k("relay.mail.deleteAccount.thisIsTheLastEmail"),
            ..Body::default()
        },
    }
}

/// La version texte : la même chose, sans mise en forme ; le code en retrait.
fn text_of(lang: Lang, hello: &str, body: &Body) -> String {
    let mut parts = vec![body.heading.clone(), hello.to_string(), body.text.clone()];
    if let Some(code) = &body.code {
        parts.push(format!("    {code}"));
    }
    if let Some((label, main, sub)) = &body.detail {
        let sub = if sub.is_empty() { String::new() } else { format!("\n{sub}") };
        parts.push(format!("{label}{} {main}{sub}", t(lang, "\u{A0}:", ":")));
    }
    for (label, url) in body.button.iter().chain(&body.link) {
        parts.push(format!("{label}\n{url}"));
    }
    if !body.note.is_empty() {
        let link = body.note_link.as_ref().map(|u| format!("\n{u}")).unwrap_or_default();
        parts.push(format!("{}{link}", body.note.replace('*', "")));
    }
    // Les messageries reconnaissent « -- » : ce qui suit est un pied.
    parts.push(format!("-- \n{}", body.reason));
    parts.join("\n\n") + "\n"
}

/// La police de la charte, si la personne l'a ; sinon celle de sa messagerie.
const FONT: &str = "Archivo,Helvetica,Arial,sans-serif";
const MONO: &str = "'Martian Mono',Menlo,Consolas,monospace";
/// Les couleurs de la charte 0.90 (brand/v3), fond clair ; le fond sombre est dans [`DARK`].
const INK: &str = "#0B1117";
const MUTED: &str = "#55636E";
const PAPER: &str = "#F2F5F6";
const LINE: &str = "#D8E0E4";
const SIGNAL: &str = "#08779E";
/// Les messageries qui suivent le thème sombre lisent cette feuille ; les autres gardent le clair, écrit en ligne.
const DARK: &str = "@media(prefers-color-scheme:dark){.kf{background:#05070A!important}.kc{background:#0E141A!important;color:#E3EDF0!important}.kc h1,.kc a,.kt{color:#E3EDF0!important}.kd,.kn{background:#141B23!important}.kd{border-color:#5CC8E8!important}.km,.kc .km a{color:#8A99A3!important}.kb,.kc .kb a{background:#5CC8E8!important;color:#05070A!important}.kl{border-color:#2B3742!important}.ke{background:#1E2832!important;color:#B4C2C9!important}}";

/// La version HTML : des tableaux et des styles en ligne, pour Outlook et les webmails. Une seule
/// image, le symbole à côté du nom : sans elle, tout se lit.
fn html_of(site: &str, lang: Lang, hello: &str, body: &Body) -> String {
    let table = "role=\"presentation\" cellpadding=\"0\" cellspacing=\"0\" border=\"0\"";
    let p = |class: &str, style: &str, html: &str| {
        let class = if class.is_empty() { String::new() } else { format!(" class=\"{class}\"") };
        format!("<p{class} style=\"margin:16px 0 0;{style}\">{html}</p>\n")
    };
    let mut inner = format!("{}{}", p("", "", &esc(hello)), p("", "", &esc(&body.text)));
    if let Some(code) = &body.code {
        inner.push_str(&format!(
            "<table {table} width=\"100%\" style=\"margin:16px 0 0;\"><tr><td class=\"kn\" align=\"center\" style=\"padding:16px 0;background:{PAPER};border-radius:8px;font:600 34px/1 {MONO};letter-spacing:.04em;\">{}</td></tr></table>\n",
            code_html(code)
        ));
    }
    if let Some((label, main, sub)) = &body.detail {
        let sub = if sub.is_empty() { String::new() } else { format!("<div class=\"km\" style=\"font-size:15px;color:{MUTED};\">{}</div>", esc(sub)) };
        inner.push_str(&format!(
            "<table {table} width=\"100%\" style=\"margin:16px 0 0;\"><tr><td class=\"kd\" style=\"padding:14px 18px;border-left:3px solid {SIGNAL};background:{PAPER};font:400 16px/1.55 {FONT};\"><div class=\"km\" style=\"font-size:15px;color:{MUTED};\">{}</div><b style=\"font-weight:700;\">{}</b>{sub}</td></tr></table>\n",
            esc(label),
            esc(main)
        ));
    }
    if let Some((label, url)) = &body.button {
        inner.push_str(&format!(
            "<table {table} style=\"margin:16px 0 0;\"><tr><td class=\"kb\" bgcolor=\"{SIGNAL}\" style=\"border-radius:6px;background:{SIGNAL};mso-padding-alt:14px 24px;\"><a href=\"{}\" style=\"display:inline-block;padding:14px 24px;border-radius:6px;font:700 16px/1.55 {FONT};color:#FFFFFF;text-decoration:none;\">{}</a></td></tr></table>\n",
            esc(url),
            esc(label)
        ));
    }
    if let Some((label, url)) = &body.link {
        inner.push_str(&p("", "", &format!("<a href=\"{}\" style=\"color:{INK};\">{}</a>", esc(url), esc(label))));
    }
    if !body.note.is_empty() {
        let mut note = crate::ui::strong(&esc(&body.note)).replace("<b>", "<b style=\"font-weight:620;\">");
        if let Some(url) = &body.note_link {
            // Les mots du bouton que la personne cherchera, menant là où il est.
            let words = esc(text(lang, "relay.mail.alreadyExists.forgottenPassword"));
            note = note.replacen(&words, &format!("<a href=\"{}\" style=\"color:{INK};\">{words}</a>", esc(url)), 1);
        }
        inner.push_str(&p("kl", &format!("padding-top:16px;border-top:1px solid {LINE};font-size:15px;"), &note));
    }
    let host = site.trim_start_matches("https://").trim_start_matches("http://");
    let privacy = format!("{site}/confidentialite?lang={}", lang.code());
    inner.push_str(&p(
        "km",
        &format!("font-size:14px;color:{MUTED};"),
        &format!("{}<br>{} · <a href=\"{}\" style=\"display:inline-block;padding:10px 0;color:{MUTED};\">{}</a>", esc(&body.reason), esc(host), esc(&privacy), esc(text(lang, "relay.mail.privacy"))),
    ));
    // Le nom s'écrit en lettres : il se lit sans image, et suit le thème.
    let logo = format!(
        "<table {table}><tr><td rowspan=\"2\" valign=\"top\" style=\"padding:0 7px 0 0;\"><img src=\"{}/assets/share-mail.png\" width=\"21\" height=\"21\" alt=\"\" style=\"display:block;border:0;\"></td><td style=\"font:480 20px/20px {FONT};font-stretch:125%;white-space:nowrap;\">Kyber<b style=\"font-weight:720;\">Now</b></td></tr><tr><td align=\"right\" style=\"font-size:0;line-height:0;\"><span class=\"ke\" style=\"display:inline-block;padding:0 4px 2px 14px;margin:0 2px 0 0;background:{LINE};color:#2F3B45;clip-path:polygon(13px 0,100% 0,100% 100%,0 100%);font:500 9px/11px {MONO};letter-spacing:.02em;\">SHARE</span></td></tr></table>",
        esc(site)
    );
    format!(
        "<!doctype html>\n<html lang=\"{code}\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"color-scheme\" content=\"light dark\">\n<meta name=\"supported-color-schemes\" content=\"light dark\">\n<title>{title}</title>\n<style>:root{{color-scheme:light dark}}{DARK}@media(max-width:480px){{.kc{{padding:24px 20px!important}}}}</style>\n</head>\n\
<body class=\"kf\" style=\"margin:0;padding:0;background:{PAPER};\">\n<div style=\"display:none;max-height:0;overflow:hidden;opacity:0;\">{preview}</div>\n\
<table {table} width=\"100%\"><tr><td class=\"kf\" align=\"center\" style=\"padding:26px 10px 50px;background:{PAPER};\">\n\
<!--[if mso]><table {table} width=\"560\" align=\"center\"><tr><td><![endif]-->\n\
<table {table} width=\"100%\" style=\"max-width:560px;text-align:left;\"><tr><td class=\"kc\" style=\"padding:32px 36px 28px;border-radius:8px;background:#FFFFFF;color:{INK};font:400 16px/1.55 {FONT};text-wrap:pretty;overflow-wrap:anywhere;word-break:break-word;\">\n\
{logo}\n<h1 style=\"margin:25.6px 0 0;font:700 25px/1.2 {FONT};letter-spacing:-.01em;color:{INK};\">{heading}</h1>\n{inner}</td></tr></table>\n<!--[if mso]></td></tr></table><![endif]-->\n</td></tr></table>\n</body>\n</html>\n",
        code = lang.code(),
        title = esc(&body.subject),
        // La phrase sert d'aperçu dans la liste des e-mails.
        preview = esc(&body.text),
        heading = esc(&body.heading),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SITE: &str = "https://share.test";

    fn all() -> Vec<Message<'static>> {
        let (when, account) = ("28 décembre 2026 à 14:32 (UTC)", "https://share.test/c");
        let shared = |has_account: bool, pending| Message::ComputerShared { by: "Ana *<b>*", from: "ana@exemple.org", computer: "PC <du> salon", rights: "Ouvrir le bureau", until: has_account.then_some("31 janvier 2027"), has_account, pending, link: account };
        let invite = |kind, role, has_account| Message::OrgInvite { by: "Ana", from: "ana@exemple.org", org: "Les Lignes <du> Claires", kind, role, has_account, link: account };
        vec![
            Message::Verify { code: "123456", link: "https://share.test/compte/verifier?jeton=x&lang=fr" },
            Message::Reset { link: "https://share.test/x" },
            Message::SignupTaken { sign_in: "https://share.test/s", forgot: "https://share.test/f" },
            Message::TotpChanged { on: true, when, from: "Firefox, Windows", account, forgot: "https://share.test/oubli" },
            Message::TotpChanged { on: false, when, from: "Safari, iPhone", account, forgot: "https://share.test/oubli" },
            Message::PasswordChanged { when, from: "", account, forgot: "https://share.test/oubli", after: After::Codes },
            Message::PasswordChanged { when, from: "", account, forgot: "https://share.test/oubli", after: After::Passkey },
            Message::PasswordChanged { when, from: "", account, forgot: "https://share.test/oubli", after: After::Person },
            Message::CodesRemoved { when, account, forgot: "https://share.test/oubli" },
            Message::PersonAccepted { when, account, forgot: "https://share.test/oubli" },
            Message::NewDevice { device: "iPad de Léa", computer: "PC du salon", person: None, when, link: account },
            Message::NewDevice { device: "", computer: "PC <du> salon", person: Some("Léa"), when, link: account },
            shared(true, true),
            shared(true, false),
            shared(false, false),
            invite(Kind::Team, Role::Member, true),
            invite(Kind::Family, Role::Member, true),
            invite(Kind::Team, Role::Admin, false),
            invite(Kind::Team, Role::Owner, true),
            Message::PasskeyAdded { name: "Chrome, Mac", when, account, forgot: "https://share.test/oubli" },
            Message::AccountDeleted,
            Message::AdminOpened { by: "Camille", computer: "PC du salon", when, manager: false, link: account },
            Message::AdminOpened { by: "", computer: "PC de l’atelier", when, manager: true, link: account },
        ]
    }

    #[test]
    fn e_mails_dans_les_deux_langues() {
        let fr = compose(SITE, "a@exemple.org", "Ana", Lang::Fr, Message::Verify { code: "123456", link: "https://share.test/compte/verifier?jeton=x" });
        assert_eq!(fr.subject, "Votre code KyberNow\u{202F}: 123 456");
        assert!(fr.text.starts_with("Vérifiez votre adresse\n\nBonjour Ana,"));
        assert!(fr.text.contains("    123456\n") && fr.text.contains("Vérifier mon adresse\nhttps://share.test/compte/verifier?jeton=x"));
        // Le code d'un seul tenant : sans ses balises, il reste juste.
        let code = fr.html.split("class=\"kn\"").nth(1).and_then(|r| r.split_once('>')).and_then(|(_, r)| r.split_once("</td>")).unwrap().0;
        let bare: String = code.split('<').map(|part| part.split_once('>').map_or(part, |(_, text)| text)).collect();
        assert_eq!(bare, "123456", "{code}");
        assert!(code.contains("padding-left:") && fr.html.contains("href=\"https://share.test/compte/verifier?jeton=x\""));
        let en = compose(SITE, "a@exemple.org", "", Lang::En, Message::Reset { link: "https://share.test/x" });
        assert!(en.text.contains("\n\nHello,\n\n"), "{}", en.text);
        for m in all() {
            for lang in [Lang::Fr, Lang::En] {
                let mail = compose(SITE, "a@exemple.org", "Léo <i>", lang, m);
                assert!(!mail.subject.is_empty() && mail.text.contains("\n\n-- \n") && !mail.text.contains("*Vous") && !mail.text.contains(" ?*"), "{}", mail.text);
                assert!(!mail.text.contains('\u{2014}') && !mail.html.contains('\u{2014}'), "tiret cadratin");
                assert!(!mail.text.contains('{') && !mail.subject.contains('{'), "variable oubliée : {}", mail.text);
                // Un nom ne devient jamais une balise ; une seule image, du relais ; ni script ni feuille du dehors.
                for bad in ["<du>", "<i>", "<b>*", "<script", "<link", "@import", "url("] {
                    assert!(!mail.html.contains(bad), "{bad} : {}", mail.subject);
                }
                assert_eq!(mail.html.matches("<img ").count(), 1);
                assert!(mail.html.contains("<img src=\"https://share.test/assets/share-mail.png\""));
                // Chaque lien de la version mise en forme est aussi dans le texte (sauf la confidentialité).
                for url in mail.html.split("href=\"").skip(1).map(|r| r.split('"').next().unwrap().replace("&amp;", "&")).filter(|u| !u.contains("/confidentialite")) {
                    assert!(mail.text.contains(&url), "{url}");
                }
                if lang == Lang::Fr {
                    for bad in [" :", " ?", " ;", " !"] {
                        assert!(!mail.text.contains(bad), "typographie : {}", mail.text);
                    }
                }
            }
        }
    }

    /// Une alerte de sécurité mène à « Mot de passe oublié » : le bouton, lui, demande le mot de passe.
    #[test]
    fn les_alertes_menent_au_mot_de_passe_oublie() {
        let (when, account, forgot) = ("28 décembre 2026", "https://share.test/compte?lang=fr", "https://share.test/compte/oubli?lang=fr");
        for m in [
            Message::PasswordChanged { when, from: "Safari, Mac", account, forgot, after: After::Nothing },
            Message::CodesRemoved { when, account, forgot },
            Message::PersonAccepted { when, account, forgot },
            Message::TotpChanged { on: true, when, from: "", account, forgot },
            Message::PasskeyAdded { name: "Clé", when, account, forgot },
        ] {
            for lang in [Lang::Fr, Lang::En] {
                let mail = compose(SITE, "a@exemple.org", "Ana", lang, m);
                let words = text(lang, "relay.mail.alreadyExists.forgottenPassword");
                assert!(mail.html.contains(&format!("<a href=\"{forgot}\" style=\"color:{INK};\">{words}</a>")), "{}", mail.html);
                assert!(mail.text.contains(&format!("\n{forgot}\n")), "{}", mail.text);
            }
        }
        // Un navigateur inconnu ne laisse pas de ligne vide.
        let mail = compose(SITE, "a@exemple.org", "Ana", Lang::Fr, Message::PasswordChanged { when, from: "", account, forgot, after: After::Nothing });
        assert!(!mail.text.contains("Depuis") && mail.text.contains("28 décembre 2026\n\n") && !mail.html.contains("Depuis"), "{}", mail.text);
    }

    /// Un nom choisi par quelqu'un ne devient jamais un lien dans un e-mail.
    #[test]
    fn un_nom_ne_devient_pas_un_lien() {
        assert_eq!(unlinked("PC 2.5 de Léa, 3e étage"), "PC 2.5 de Léa, 3e étage");
        let name = "Ana https://ailleurs.test www.ailleurs.test";
        let link = "https://share.test/c";
        for m in [
            Message::ComputerShared { by: name, from: "ana@exemple.org", computer: name, rights: "Ouvrir le bureau", until: None, has_account: false, pending: false, link },
            Message::OrgInvite { by: name, from: "ana@exemple.org", org: name, kind: Kind::Team, role: Role::Member, has_account: true, link },
            Message::NewDevice { device: name, computer: name, person: Some(name), when: "28 décembre 2026", link },
            Message::AdminOpened { by: name, computer: name, when: "28 décembre 2026", manager: true, link },
        ] {
            let mail = compose(SITE, "a@exemple.org", name, Lang::Fr, m);
            for part in [&mail.text, &mail.html, &mail.subject] {
                assert!(!part.contains("ailleurs.test") && !part.contains("://ailleurs") && !part.contains("www.ailleurs"), "{part}");
            }
        }
    }

    #[test]
    fn compte_supprime_et_outlook() {
        let mail = compose(SITE, "a@exemple.org", "Ana", Lang::Fr, Message::AccountDeleted);
        assert!(mail.text.contains("Ce n’était pas vous\u{202F}? Écrivez tout de suite à la personne qui tient"), "{}", mail.text);
        // Outlook ancien : la largeur et l'espace du bouton viennent des tableaux.
        let mail = compose(SITE, "a@exemple.org", "Ana", Lang::Fr, Message::Reset { link: "https://share.test/x" });
        assert!(mail.html.contains("<!--[if mso]><table") && mail.html.contains("width=\"560\" align=\"center\""));
        assert_eq!(mail.html.matches("<!--[if mso]>").count(), mail.html.matches("<![endif]-->").count());
        assert!(mail.html.contains("mso-padding-alt:14px 24px") && mail.html.contains("bgcolor=\"#08779E\""));
        assert!(mail.html.contains("word-break:break-word"));
    }

    /// Écrit les e-mails dans `KN_PAGES_DIR` pour les regarder : `KN_PAGES_DIR=… cargo test ecrire_les_e_mails -- --ignored`.
    #[test]
    #[ignore]
    fn ecrire_les_e_mails() {
        let dir = std::path::PathBuf::from(std::env::var("KN_PAGES_DIR").expect("KN_PAGES_DIR"));
        let site = std::env::var("KN_MAIL_SITE").unwrap_or_else(|_| SITE.into());
        for (i, m) in all().into_iter().enumerate() {
            for lang in [Lang::Fr, Lang::En] {
                let mail = compose(&site, "a@exemple.org", "Ana", lang, m);
                std::fs::write(dir.join(format!("mail-{i:02}-{}.html", lang.code())), &mail.html).unwrap();
                std::fs::write(dir.join(format!("mail-{i:02}-{}.txt", lang.code())), &mail.text).unwrap();
            }
        }
    }
}
