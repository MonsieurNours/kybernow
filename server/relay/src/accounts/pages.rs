//! Les pages des comptes (`/compte/…`), en français ou en anglais, sur le
//! modèle de la maquette (rangée « Inscription et connexion ») : le logo de
//! KyberNow Share en haut, une carte, des formulaires sans script.
//!
//! Lot 1b : « Continuer avec une passkey », « Ajouter une passkey », la liste
//! des passkeys, l'export des données et « Supprimer le compte ». Les
//! formulaires des passkeys (`data-passkey`) sont cachés tant que
//! `/assets/passkey.js`, le seul script des pages, ne les montre pas : sans
//! script, ou dans un navigateur sans WebAuthn, tout passe par le mot de passe.
//!
//! Lots 4 et 5 : la console (`console_pages.rs`), la barre de la console sur
//! la page du compte, le choix du propriétaire sur « Rattacher ».
//!
//! Lot 2 et moitié relais du lot 3 : « Rattacher {nom} », les ordinateurs
//! rattachés et les appareils connectés sur la page du compte, « Connecter
//! KyberNow Link sur {appareil} ? » et la page `/tv`.

use super::password::Weak;

/// La console des lots 4 et 5 : « Ordinateurs », « Personnes », « Organisation », « Déployer des Stations ».
#[path = "console_pages.rs"]
pub mod console;
use crate::assets;
use crate::pages::{Lang, t};
use crate::textes::fill;
use crate::ui::{self, Field, Gate, h, h_with};

/// Échappe un texte pour le HTML (adresses, noms, appareils).
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Le texte d'un `<title>` (REL-01) : les appelants passent tantôt du texte brut (un nom d'ordinateur
/// ou d'équipe), tantôt un fragment déjà échappé (le même que le `<h1>`). On retire les balises, on
/// décode les cinq entités que produit [`esc`], puis on échappe tout : rien ne sort du `<title>`,
/// quelle que soit l'entrée.
pub fn title_text(s: &str) -> String {
    let mut plain = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' if !in_tag => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if in_tag => {}
            _ => plain.push(c),
        }
    }
    let plain = plain.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    esc(&plain)
}

/// Les scripts d'une page (REL-37 : un seul endroit) : `passkey.js` là où il y a une passkey,
/// `tz.js` là où une date de fin attend le fuseau du navigateur (REL-29).
pub fn page_scripts(body: &str) -> String {
    let mut out = String::new();
    if body.contains("data-passkey=\"") || body.contains(" data-passkey-link") {
        out.push_str(&format!("\n<script src=\"{}\" defer></script>", assets::url("passkey.js")));
    }
    if body.contains(" data-tz") {
        out.push_str(&format!("\n<script src=\"{}\" defer></script>", assets::url("tz.js")));
    }
    out
}

/// Le champ caché du fuseau, à côté d'un champ `fin` (REL-29).
pub fn tz_field() -> &'static str {
    "<input type=\"hidden\" name=\"tz\" value=\"\" data-tz>"
}

/// Encode une valeur pour une adresse (`?appareil=iPad%20de%20L%C3%A9a`).
pub fn pct(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `/compte/connexion?motdepasse=1` : la page entière (mot de passe, passkey), même quand la
/// connexion part directement chez l'unique fournisseur en `only` (docs/relais-prive-et-sso.md, 2).
pub const PASSWORD_PAGE: &str = "motdepasse";

/// Ce que toutes les pages des comptes savent de la requête.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    pub lang: Lang,
    /// Le jeton CSRF des formulaires.
    pub csrf: &'a str,
    /// La page vient d'une app (`?appareil=…`, lot 3) : pas d'inscription.
    pub appareil: Option<&'a str>,
    /// Le défi WebAuthn de la page (connexion, confirmation par passkey) ; vide : pas de passkey.
    pub challenge: &'a str,
}

impl View<'_> {
    /// `?lang=fr[&appareil=…]`, pour les liens et les formulaires.
    pub fn q(&self) -> String {
        self.q_lang(self.lang)
    }

    fn q_lang(&self, lang: Lang) -> String {
        match self.appareil {
            Some(a) => format!("?lang={}&appareil={}", lang.code(), esc(&pct(a))),
            None => format!("?lang={}", lang.code()),
        }
    }

    fn tr(&self, fr: &str, en: &str) -> String {
        t(self.lang, fr, en)
    }

    fn csrf_field(&self) -> String {
        format!(r#"<input type="hidden" name="csrf" value="{}">"#, esc(self.csrf))
    }

    /// Un formulaire en POST vers `path`, avec la langue et le jeton CSRF.
    fn form(&self, path: &str, class: &str, inner: &str) -> String {
        let class = if class.is_empty() { String::new() } else { format!(r#" class="{class}""#) };
        format!("<form method=\"post\" action=\"{path}{q}\"{class}>\n{csrf}\n{inner}\n</form>", q = self.q(), csrf = self.csrf_field())
    }
}

/// Un avis au-dessus d'un formulaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    BadCredentials,
    /// Trop d'essais : réessayer dans ce nombre de minutes.
    TooMany(u64),
    FormExpired,
    WrongCode,
    /// Le code reçu par e-mail ne vaut plus.
    CodeGone,
    Resent,
    BadEmail,
    NameMissing,
    Weak(Weak),
    PasswordChanged,
    Verified,
    BadPassword,
    /// Compte pas encore vérifié, et le relais n'envoie pas d'e-mails.
    UnverifiedNoMail,
    /// Cette adresse se connecte par le fournisseur d'identité du relais (SSO, `only`).
    UseSso,
    TotpOn,
    TotpOff,
    SessionClosed,
    /// Lot 2 : un ordinateur détaché depuis la console.
    StationDetached,
    /// Lot 3 : un appareil déconnecté.
    DeviceClosed,
    /// Lot 1b : la case « conditions et confidentialité » n'est pas cochée.
    TermsMissing,
    PasskeyFailed,
    PasskeyAdded,
    PasskeyRenamed,
    PasskeyRemoved,
    /// Lot 4 : la console (personnes et droits).
    PersonAdded,
    InviteSent,
    AccessChanged,
    AccessRemoved,
    NoRights,
    BadDate,
    /// Le droit Administrer, ou gérer une organisation, demande la double authentification.
    NeedTwoFactor,
    NotAllowed,
    /// Lot 5 : les organisations.
    OrgCreated,
    OrgRenamed,
    OrgNameMissing,
    MemberAdded,
    RoleChanged,
    MemberRemoved,
    InviteCancelled,
    LastOwner,
    OrgLeft,
    /// REL-11 : une invitation acceptée, ou refusée, dans son espace.
    InviteAccepted,
    InviteDeclined,
    GroupCreated,
    GroupTaken,
    GroupDeleted,
    GroupChanged,
    TokenRevoked,
    BadNumber,
    /// Liens d'accès (docs/comptes.md, « Regarder, liens d'accès et groupes d'ordinateurs »).
    LinkRevoked,
    TooManyLinks,
    LinkAccepted,
    /// Invitations, ajout de membres (docs/comptes.md, « Invitations, ajout de membres et sessions ») :
    /// « {nom} avait déjà accès : ses droits sont mis à jour. »
    AccessUpdated(String),
    /// « {nom} en fait déjà partie. »
    AlreadyMember(String),
    /// « Invitation renvoyée à {adresse}. »
    InviteResent(String),
    /// « Invitation déjà renvoyée il y a moins d'une heure. »
    ResentTooSoon,
    /// Déplacer un ordinateur (docs/comptes.md, « Réglages synchronisés et déplacer un ordinateur ») :
    /// « {ordinateur} est maintenant à {destination}. »
    Moved(String, String),
    /// « Vous ne gérez pas {destination}. »
    NotManager(String),
    /// Un compte de démonstration ne change pas sa sécurité (`kybernow-relay accounts demo`).
    DemoAccount,
    /// SSO et comptes (docs/relais-prive-et-sso.md, 6) : compte suspendu par le gestionnaire du relais.
    Suspended,
    /// « Votre compte est lié à {fournisseur}. »
    SsoLinked(String),
    /// « Votre compte n'est plus lié à {fournisseur}. »
    SsoUnlinked(String),
    /// « Cette identité {fournisseur} est déjà liée à un autre compte. »
    SsoTaken(String),
    /// Délier : il ne resterait aucun moyen de se connecter.
    SsoLastWay(String),
}

impl Notice {
    fn is_ok(&self) -> bool {
        matches!(
            self,
            Notice::Resent
                | Notice::PasswordChanged
                | Notice::Verified
                | Notice::TotpOn
                | Notice::TotpOff
                | Notice::SessionClosed
                | Notice::StationDetached
                | Notice::DeviceClosed
                | Notice::PasskeyAdded
                | Notice::PasskeyRenamed
                | Notice::PasskeyRemoved
                | Notice::PersonAdded
                | Notice::InviteSent
                | Notice::AccessChanged
                | Notice::AccessRemoved
                | Notice::OrgCreated
                | Notice::OrgRenamed
                | Notice::MemberAdded
                | Notice::RoleChanged
                | Notice::MemberRemoved
                | Notice::InviteCancelled
                | Notice::OrgLeft
                | Notice::InviteAccepted
                | Notice::InviteDeclined
                | Notice::GroupCreated
                | Notice::GroupDeleted
                | Notice::GroupChanged
                | Notice::TokenRevoked
                | Notice::LinkRevoked
                | Notice::LinkAccepted
                | Notice::AccessUpdated(_)
                | Notice::InviteResent(_)
                | Notice::Moved(..)
                | Notice::SsoLinked(_)
                | Notice::SsoUnlinked(_)
        )
    }

    /// Le texte de l'avis, en HTML (un nom ou une adresse y est échappé).
    pub fn text(&self, lang: Lang) -> String {
        let tr = |f: &str, e: &str| t(lang, f, e);
        match self {
            Notice::BadCredentials => tr("Adresse e-mail ou mot de passe incorrect.", "Incorrect email address or password."),
            Notice::TooMany(min) => {
                let min = (*min).max(1);
                match lang {
                    Lang::Fr => t(lang, &format!("Trop d’essais : réessayez dans {min} min."), ""),
                    Lang::En => format!("Too many attempts: try again in {min} min."),
                }
            }
            Notice::FormExpired => tr("Le formulaire a expiré : réessayez.", "The form expired: try again."),
            Notice::WrongCode => tr("Code incorrect ou expiré.", "Incorrect or expired code."),
            Notice::CodeGone => tr("Ce code ne vaut plus : demandez un nouvel e-mail.", "This code is no longer valid: ask for a new email."),
            Notice::Resent => tr(
                "Un nouvel e-mail vient de partir. Pensez à regarder dans les indésirables.",
                "A new email is on its way. Check your spam folder too.",
            ),
            Notice::BadEmail => tr("Cette adresse e-mail ne semble pas valide.", "This email address doesn’t look valid."),
            Notice::NameMissing => tr("Entrez votre nom.", "Enter your name."),
            Notice::Weak(w) => weak_text(lang, *w),
            Notice::PasswordChanged => tr("Mot de passe changé : connectez-vous avec le nouveau.", "Password changed: sign in with the new one."),
            Notice::Verified => tr("Adresse vérifiée : connectez-vous.", "Address verified: sign in."),
            Notice::BadPassword => tr("Mot de passe incorrect.", "Incorrect password."),
            Notice::UseSso => tr(
                "Pour cette adresse, connectez-vous avec le bouton de votre entreprise, au-dessus.",
                "For this address, sign in with your company’s button above.",
            ),
            Notice::UnverifiedNoMail => tr(
                "Cette adresse n’est pas vérifiée et ce relais n’envoie pas d’e-mails : demandez à son administrateur.",
                "This address isn’t verified and this relay doesn’t send email: ask its administrator.",
            ),
            Notice::TotpOn => tr("Double authentification activée.", "Two-factor authentication is on."),
            Notice::TotpOff => tr("Double authentification coupée.", "Two-factor authentication is off."),
            Notice::SessionClosed => tr("Session fermée.", "Session closed."),
            Notice::StationDetached => tr("Ordinateur détaché.", "Computer detached."),
            Notice::DeviceClosed => tr("Appareil déconnecté.", "Device disconnected."),
            Notice::TermsMissing => tr(
                "Cochez la case pour accepter les conditions d’utilisation et la politique de confidentialité.",
                "Tick the box to accept the terms of use and the privacy policy.",
            ),
            Notice::PasskeyFailed => tr(
                "La passkey n’a pas été acceptée : réessayez, ou utilisez votre mot de passe.",
                "The passkey wasn’t accepted: try again, or use your password.",
            ),
            Notice::PasskeyAdded => tr("Passkey ajoutée.", "Passkey added."),
            Notice::PasskeyRenamed => tr("Passkey renommée.", "Passkey renamed."),
            Notice::PasskeyRemoved => tr("Passkey retirée.", "Passkey removed."),
            Notice::PersonAdded => tr(
                "Personne ajoutée : l’ordinateur apparaît dans ses apps, et un e-mail le lui dit.",
                "Person added: the computer shows up in their apps, and an email tells them.",
            ),
            Notice::InviteSent => tr(
                "Invitation envoyée : l’accès compte dès que la personne l’accepte, ou dès qu’elle crée son compte avec cette adresse.",
                "Invitation sent: access counts as soon as the person accepts it, or creates their account with this address.",
            ),
            Notice::AccessChanged => tr("Accès enregistré.", "Access saved."),
            Notice::AccessRemoved => tr("Accès retiré.", "Access removed."),
            Notice::NoRights => tr("Cochez au moins un droit.", "Tick at least one right."),
            Notice::BadDate => tr("Cette date ne va pas : une date à venir, au format jj/mm/aaaa.", "This date doesn’t work: a date to come, as dd/mm/yyyy."),
            Notice::Suspended => tr(
                "Ce compte est suspendu par le gestionnaire de ce relais. Demandez-lui de le réactiver.",
                "This account is suspended by this relay’s manager. Ask them to turn it back on.",
            ),
            Notice::SsoLinked(p) => match lang {
                Lang::Fr => t(lang, &format!("Votre compte est lié à {} : vous pouvez vous connecter avec.", esc(p)), ""),
                Lang::En => format!("Your account is linked to {}: you can sign in with it.", esc(p)),
            },
            Notice::SsoUnlinked(p) => match lang {
                Lang::Fr => t(lang, &format!("Votre compte n’est plus lié à {}.", esc(p)), ""),
                Lang::En => format!("Your account is no longer linked to {}.", esc(p)),
            },
            Notice::SsoTaken(p) => match lang {
                Lang::Fr => t(lang, &format!("Cette identité {} est déjà liée à un autre compte.", esc(p)), ""),
                Lang::En => format!("This {} identity is already linked to another account.", esc(p)),
            },
            Notice::SsoLastWay(p) => match lang {
                Lang::Fr => t(
                    lang,
                    &format!("Ajoutez d’abord un mot de passe ou une passkey : sans {}, vous ne pourriez plus vous connecter.", esc(p)),
                    "",
                ),
                Lang::En => format!("First add a password or a passkey: without {}, you couldn’t sign in any more.", esc(p)),
            },
            Notice::DemoAccount => tr(
                "Ce compte de démonstration ne peut pas changer sa sécurité (double authentification, passkeys, mot de passe).",
                "This demo account can’t change its security (two-factor authentication, passkeys, password).",
            ),
            Notice::NeedTwoFactor => tr(
                "Activez d’abord la double authentification (ou ajoutez une passkey) sur votre compte.",
                "First turn on two-factor authentication (or add a passkey) on your account.",
            ),
            Notice::NotAllowed => tr("Vous ne pouvez pas faire cela ici.", "You can’t do that here."),
            Notice::OrgCreated => tr("C’est créé : vous en êtes propriétaire. Invitez maintenant ses membres.", "Created: you are its owner. Now invite its members."),
            Notice::OrgRenamed => tr("Nom changé.", "Name changed."),
            Notice::OrgNameMissing => tr("Entrez un nom.", "Enter a name."),
            Notice::MemberAdded => tr("Membre ajouté, et prévenu par e-mail.", "Member added, and told by email."),
            Notice::RoleChanged => tr("Rôle changé.", "Role changed."),
            Notice::MemberRemoved => tr("Membre retiré.", "Member removed."),
            Notice::InviteCancelled => tr("Invitation annulée.", "Invitation cancelled."),
            Notice::LastOwner => tr(
                "Il faut toujours au moins un propriétaire : nommez-en un autre d’abord.",
                "There must always be at least one owner: name another one first.",
            ),
            Notice::InviteAccepted => tr("Invitation acceptée.", "Invitation accepted."),
            Notice::InviteDeclined => tr("Invitation refusée.", "Invitation declined."),
            Notice::OrgLeft => tr("Vous êtes parti. Ses ordinateurs ne vous sont plus ouverts.", "You left. Its computers are no longer open to you."),
            Notice::GroupCreated => tr("Groupe créé.", "Group created."),
            Notice::GroupTaken => tr("Un groupe porte déjà ce nom.", "A group already has this name."),
            Notice::GroupDeleted => tr("Groupe supprimé.", "Group deleted."),
            Notice::GroupChanged => tr("Groupe changé.", "Group changed."),
            Notice::TokenRevoked => tr(
                "Jeton révoqué : plus aucune Station ne s’enrôle avec lui ; celles déjà rattachées restent.",
                "Token revoked: no more Stations enroll with it; those already attached stay.",
            ),
            Notice::BadNumber => tr("Ce nombre ne va pas.", "This number doesn’t work."),
            Notice::LinkRevoked => tr("Lien révoqué : il ne servira plus.", "Link revoked: it won’t work anymore."),
            Notice::TooManyLinks => tr("Révoquez un lien avant d’en créer un autre.", "Revoke a link before creating another one."),
            Notice::LinkAccepted => tr("C’est fait : l’ordinateur est dans vos ordinateurs.", "Done: the computer is now in your computers."),
            Notice::AccessUpdated(name) => match lang {
                Lang::Fr => t(lang, &format!("{} avait déjà accès : ses droits sont mis à jour.", esc(name)), ""),
                Lang::En => format!("{} already had access: their rights are updated.", esc(name)),
            },
            Notice::AlreadyMember(name) => match lang {
                Lang::Fr => t(lang, &format!("{} en fait déjà partie.", esc(name)), ""),
                Lang::En => format!("{} is already a member.", esc(name)),
            },
            Notice::InviteResent(email) => match lang {
                Lang::Fr => t(lang, &format!("Invitation renvoyée à {}.", esc(email)), ""),
                Lang::En => format!("Invitation resent to {}.", esc(email)),
            },
            Notice::ResentTooSoon => tr("Invitation déjà renvoyée il y a moins d’une heure.", "Invitation already resent less than an hour ago."),
            Notice::Moved(computer, dest) => match lang {
                Lang::Fr => t(lang, &format!("{} est maintenant à {}.", esc(computer), esc(dest)), ""),
                Lang::En => format!("{} now belongs to {}.", esc(computer), esc(dest)),
            },
            Notice::NotManager(dest) => match lang {
                Lang::Fr => t(lang, &format!("Vous ne gérez pas {}.", esc(dest)), ""),
                Lang::En => format!("You don’t manage {}.", esc(dest)),
            },
        }
    }
}

/// Pourquoi un mot de passe est refusé.
pub fn weak_text(lang: Lang, weak: Weak) -> String {
    match weak {
        Weak::TooShort => t(lang, "Le mot de passe a 10 caractères au moins.", "The password needs at least 10 characters."),
        Weak::TooLong => t(lang, "Le mot de passe a 256 caractères au plus.", "The password can have at most 256 characters."),
        Weak::Known => t(lang, "Ce mot de passe est trop connu : choisissez-en un autre.", "This password is too common: choose another one."),
        Weak::LikeEmail => t(lang, "Le mot de passe ne peut pas être votre adresse e-mail.", "The password can’t be your email address."),
    }
}

fn notice_html(lang: Lang, notice: Option<Notice>) -> String {
    match notice {
        None => String::new(),
        Some(n) if n.is_ok() => format!("<p class=\"notice ok\" role=\"status\">{}</p>\n", n.text(lang)),
        Some(n) => format!("<p class=\"notice\" role=\"alert\">{}</p>\n", n.text(lang)),
    }
}

/// Un champ : l'étiquette, puis le champ.
fn field(label: &str, input: &str) -> String {
    format!("<div class=\"field\">\n<label class=\"mono-label\"{for_}>{label}</label>\n{input}\n</div>", for_ = input_id(input))
}

fn input_id(input: &str) -> String {
    input.split("id=\"").nth(1).and_then(|r| r.split('"').next()).map(|id| format!(" for=\"{id}\"")).unwrap_or_default()
}

/// Le document d'une page des comptes (REL-37 : un seul gabarit, pour les pages seules, la
/// console et le tour d'accueil). `title` est échappé ici, quoi qu'on lui passe (REL-01) ;
/// `head_extra` : des balises de plus dans `<head>` (un rafraîchissement) ; les scripts suivent
/// le contenu ([`page_scripts`]).
pub fn document(lang: Lang, title: &str, head_extra: &str, body_class: &str, inner: &str) -> String {
    format!(
        r##"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="dark">
<meta name="theme-color" content="#05070A">
<meta name="robots" content="noindex">{head_extra}
<link rel="icon" type="image/svg+xml" href="{favicon}">
<link rel="preload" href="{font}" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="{css}">
<title>{title} · KyberNow</title>{script}
</head>
<body class="{body_class}">
{inner}
</body>
</html>
"##,
        lang = lang.code(),
        title = title_text(title),
        favicon = assets::url("kybernow-favicon.svg"),
        font = assets::url("archivo.woff2"),
        css = assets::url("share.css"),
        script = page_scripts(inner),
    )
}

/// Un rafraîchissement sans script vers `target` (le retour vers l'app, l'ouverture d'Admin).
pub fn refresh_to(target: &str) -> String {
    format!("\n<meta http-equiv=\"refresh\" content=\"0;url={}\">", esc(target))
}

fn password_input(id: &str, autocomplete: &str) -> String {
    let min = if autocomplete == "new-password" { r#" minlength="10""# } else { "" };
    format!(r#"<input id="{id}" name="password" type="password" autocomplete="{autocomplete}" maxlength="256"{min} required>"#)
}

/// Une session ouverte, sur la page du compte.
#[derive(Debug, Clone)]
pub struct SessionView {
    pub id: i64,
    pub device: String,
    pub created_at: i64,
    pub seen_at: i64,
    pub current: bool,
}

/// Ce que montre la page du compte.
#[derive(Debug, Clone)]
pub struct AccountView {
    pub email: String,
    pub name: String,
    pub totp_on: bool,
    pub recovery_left: usize,
    pub sessions: Vec<SessionView>,
    /// Lot 2 : les ordinateurs rattachés au compte.
    pub computers: Vec<ComputerView>,
    /// Lot 3 : les appareils connectés (apps, téléviseurs).
    pub devices: Vec<DeviceView>,
    /// Lot 1b : les passkeys du compte, et de quoi en ajouter une (`None` : le maximum est atteint).
    pub passkeys: Vec<PasskeyView>,
    pub register: Option<Registration>,
    /// Lot 5 : ses organisations `(identifiant public, nom)`, pour la barre de la console.
    pub orgs: Vec<(String, String)>,
    /// L'heure de la page (« Utilisé il y a {durée} »).
    pub now: i64,
    /// Les fournisseurs d'identité du relais, liés ou non à ce compte (docs/relais-prive-et-sso.md, 6).
    pub sso: Vec<SsoView>,
    /// Cette session a été ouverte par le SSO : elle vaut double authentification.
    pub sso_session: bool,
}

/// Un fournisseur d'identité du relais, sur la page du compte.
#[derive(Debug, Clone)]
pub struct SsoView {
    /// Son numéro dans les réglages (`p` des formulaires).
    pub index: usize,
    pub name: String,
    pub linked: bool,
}

/// Un ordinateur rattaché, sur la page du compte.
#[derive(Debug, Clone)]
pub struct ComputerView {
    pub id: String,
    pub name: String,
    pub attached_at: i64,
    pub online: bool,
}

/// Un appareil connecté, sur la page du compte.
#[derive(Debug, Clone)]
pub struct DeviceView {
    pub id: i64,
    pub name: String,
    /// Connecté par un code (téléviseur).
    pub tv: bool,
    pub created_at: i64,
    pub seen_at: i64,
}

/// Une passkey, sur la page du compte.
#[derive(Debug, Clone)]
pub struct PasskeyView {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub seen_at: Option<i64>,
}

/// Les options d'un ajout de passkey, écrites dans le formulaire (`data-…`) pour `passkey.js`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    pub challenge: String,
    /// L'identifiant WebAuthn du compte, en base64url.
    pub user_id: String,
    pub user_name: String,
    pub display_name: String,
    /// Les passkeys déjà là (base64url) : l'authentificateur n'en crée pas une deuxième.
    pub exclude: Vec<String>,
    /// La session n'est pas récente : le mot de passe est redemandé (REL-06).
    pub password: bool,
}

/// Une durée écoulée, en mots : « 3 jours », `3 days` (« moins d'une minute » en dessous).
pub fn duration_words(lang: Lang, secs: i64) -> String {
    let secs = secs.max(0);
    let (n, fr, en) = if secs < 60 {
        return t(lang, "moins d’une minute", "less than a minute");
    } else if secs < 3600 {
        (secs / 60, "minute", "minute")
    } else if secs < 86_400 {
        (secs / 3600, "heure", "hour")
    } else {
        (secs / 86_400, "jour", "day")
    };
    let s = if n > 1 { "s" } else { "" };
    match lang {
        Lang::Fr => format!("{n} {fr}{s}"),
        Lang::En => format!("{n} {en}{s}"),
    }
}

/// Le jour d'une heure Unix (UTC) : `23/11/2026`, ou `Nov 23, 2026`.
/// Le jour d'une date de fin « jusqu'au JJ/MM » : minuit du lendemain chez la personne, à
/// 12 h près d'UTC (REL-29 : les décalages sont bornés à [-12 h, +12 h[). Midi avant la fin
/// tombe toujours dans le jour choisi.
pub fn end_date(lang: Lang, end: i64) -> String {
    date(lang, end - 43_200)
}

/// L'année, le mois et le jour (UTC) d'une heure Unix.
pub fn civil(unix: i64) -> (i64, i64, i64) {
    let days = unix.div_euclid(86_400);
    // Jours depuis 1970 vers le calendrier (H. Hinnant, « civil_from_days »).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

pub fn date(lang: Lang, unix: i64) -> String {
    let (y, m, d) = civil(unix);
    match lang {
        Lang::Fr => format!("{d:02}/{m:02}/{y}"),
        Lang::En => {
            const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{} {d}, {y}", MONTHS[(m - 1) as usize])
        }
    }
}

/// « Votre compte » (en attendant la console du lot 4).
pub fn account(v: &View<'_>, a: &AccountView, shell: &console::Shell, notice: Option<Notice>) -> String {
    let title = v.tr("Compte et sécurité", "Account and security");
    let tr = |f: &str, e: &str| v.tr(f, e);
    let protected = a.totp_on || !a.passkeys.is_empty() || a.sso_session;
    let totp = if a.totp_on {
        let left = match v.lang {
            Lang::Fr => format!("Activée · {} code{s} de secours restant{s}", a.recovery_left, s = if a.recovery_left > 1 { "s" } else { "" }),
            Lang::En => format!("On · {} recovery code{s} left", a.recovery_left, s = if a.recovery_left == 1 { "" } else { "s" }),
        };
        // Un seul mot de passe pour les deux actions : chaque bouton envoie le formulaire à sa route.
        let inner = format!(
            "{field}\n<div class=\"acct-actions\">\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\" formaction=\"/compte/codes-de-secours{q}\">{codes}</button>\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{off}</button>\n</div>",
            field = field(&tr("Mot de passe, pour confirmer", "Password, to confirm"), &password_input("password", "current-password")),
            q = v.q(),
            codes = tr("Nouveaux codes de secours", "New recovery codes"),
            off = tr("Couper", "Turn off"),
        );
        format!(
            "<div class=\"row\">{icon}<div class=\"ka-row-main\"><b>{name}</b><small>{left}</small></div><div class=\"acts\"><details class=\"acct-rename ka-more\"><summary class=\"btn btn-ghost btn-sm\">{manage}</summary>\n{form}\n</details></div></div>\n",
            icon = console::ic("shield"),
            name = tr("Double authentification", "Two-factor authentication"),
            manage = tr("Gérer", "Manage"),
            form = v.form("/compte/double-authentification/couper", "acct-sub", &inner),
        )
    } else {
        format!(
            "<div class=\"row\">{icon}<div class=\"ka-row-main\"><b>{name}</b><small>{text}</small></div><div class=\"acts\"><a class=\"btn btn-ghost btn-sm\" href=\"/compte/double-authentification{q}\">{on}</a></div></div>\n",
            icon = console::ic("shield"),
            name = tr("Double authentification", "Two-factor authentication"),
            text = tr("Un code de votre application d’authentification, en plus du mot de passe.", "A code from your authenticator app, on top of your password."),
            q = v.q(),
            on = tr("Activer", "Turn on"),
        )
    };
    // Lot 1b : les passkeys (liste, « Ajouter une passkey »), au-dessus de la double authentification ;
    // les fournisseurs d'identité du relais (SSO) d'abord.
    let passkeys = format!("{}{}", sso_html(v, a), passkeys_html(v, a));
    let sessions: String = a
        .sessions
        .iter()
        .map(|s| {
            let when = match v.lang {
                Lang::Fr => format!("Ouverte le {}, vue le {}", date(v.lang, s.created_at), date(v.lang, s.seen_at)),
                Lang::En => format!("Opened {}, last seen {}", date(v.lang, s.created_at), date(v.lang, s.seen_at)),
            };
            let act = if s.current {
                format!("<span class=\"ka-pill ka-pill-on\">{}</span>", tr("Cette session", "This session"))
            } else {
                v.form(
                    "/compte/sessions/fermer",
                    "acct-inline",
                    &format!("<input type=\"hidden\" name=\"id\" value=\"{}\">\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{}</button>", s.id, tr("Fermer", "Close")),
                )
            };
            format!("<div class=\"row\">{}<div class=\"ka-row-main\"><b>{}</b><small>{when}</small></div><div class=\"acts\">{act}</div></div>\n", console::ic("monitor"), esc(&s.device))
        })
        .collect();
    let devices = devices_html(v, &a.devices, a.now);
    let sign_out = v.form(
        "/compte/deconnexion",
        "acct-inline",
        &format!("<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{}</button>", tr("Se déconnecter", "Sign out")),
    );
    // Lot 1b : « Exporter mes données » et « Supprimer le compte ».
    let data = data_html(v);
    let state = if protected {
        format!("<span class=\"ka-pill ka-pill-on\">{}</span>", tr("Compte protégé", "Account protected"))
    } else {
        format!("<span class=\"ka-pill ka-pill-warn\">{}</span>", tr("À faire", "To do"))
    };
    let body = format!(
        "<header class=\"ka-head\"><div><h1><strong>{title}</strong></h1>\n<p class=\"ka-lede\">{lede}</p></div></header>\n{notice}<section class=\"ka-section\">\n<div class=\"ka-section-head\"><h2>{you}</h2></div>\n<div class=\"ka-list\">\n<div class=\"row\">{avatar}<div class=\"ka-row-main\"><b>{name}</b><small>{email}</small></div><div class=\"acts\">{sign_out}</div></div>\n</div>\n</section>\n<section class=\"ka-section\" id=\"securite\">\n<div class=\"ka-section-head\"><h2>{security}</h2>{state}</div>\n<div class=\"ka-list\">\n{passkeys}{totp}</div>\n</section>\n{devices}<section class=\"ka-section\">\n<div class=\"ka-section-head\"><h2>{sessions_h}</h2><small>{sessions_sub}</small></div>\n<div class=\"ka-list\">\n{sessions}</div>\n</section>\n{data}",
        lede = tr("Votre adresse, la façon dont vous vous connectez et les appareils où vous l’êtes.", "Your address, how you sign in and the devices where you are signed in."),
        notice = notice_html(v.lang, notice),
        you = tr("Vous", "You"),
        avatar = console::avatar(&a.name),
        name = esc(&a.name),
        email = esc(&a.email),
        security = tr("Sécurité", "Security"),
        sessions_h = tr("Sessions ouvertes", "Open sessions"),
        sessions_sub = tr("Dans les navigateurs", "In browsers"),
    );
    console::frame(v, shell, console::Here::Account, &title, "/compte", &body)
}

// --- Lot 2 : ordinateurs rattachés ; lot 3 : appareils connectés -------------------------

/// « Appareils connectés » sur la page du compte (rien tant qu'aucun ne l'est).
fn devices_html(v: &View<'_>, devices: &[DeviceView], now: i64) -> String {
    if devices.is_empty() {
        return String::new();
    }
    let rows: String = devices
        .iter()
        .map(|d| {
            let name = if d.name.is_empty() { v.tr("Appareil", "Device") } else { d.name.clone() };
            let how = if d.tv { v.tr("par un code", "with a code") } else { v.tr("par l’app", "from the app") };
            let ago = duration_words(v.lang, now - d.seen_at);
            let when = match v.lang {
                Lang::Fr => format!("Utilisé il y a {ago} · connecté {how} le {}", date(v.lang, d.created_at)),
                Lang::En => format!("Used {ago} ago · connected {how} {}", date(v.lang, d.created_at)),
            };
            let close = v.form(
                "/compte/appareils/deconnecter",
                "acct-inline",
                &format!(
                    "<input type=\"hidden\" name=\"id\" value=\"{}\">\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{}</button>",
                    d.id,
                    v.tr("Déconnecter", "Disconnect")
                ),
            );
            format!("<div class=\"row\">{}<div class=\"ka-row-main\"><b>{}</b><small>{when}</small></div><div class=\"acts\">{close}</div></div>\n", console::ic(if d.tv { "pad" } else { "monitor" }), esc(&name))
        })
        .collect();
    format!(
        "<section class=\"ka-section\">\n<div class=\"ka-section-head\"><h2>{}</h2><small>{}</small></div>\n<div class=\"ka-list\">\n{rows}</div>\n<p class=\"ka-muted ka-after\">{}</p>\n</section>\n",
        v.tr("Appareils connectés", "Connected devices"),
        v.tr("Ils vous montrent vos ordinateurs", "They show you your computers"),
        v.tr("Un appareil qui ne sert pas pendant 90 jours est déconnecté.", "A device unused for 90 days is signed out."),
    )
}

// --- Les pages d'entrée (version 0.90) --------------------------------------------------------

/// Où une erreur se montre : sous son champ, ou au-dessus du formulaire.
fn split_notice(lang: Lang, notice: Option<Notice>, field: impl Fn(&Notice) -> bool) -> (String, Option<String>) {
    match notice {
        None => (String::new(), None),
        Some(n) if field(&n) => (String::new(), Some(n.text(lang))),
        Some(n) => (crate::pages::notice_line(&n.text(lang), n.is_ok()), None),
    }
}

/// La page : le logo, une colonne, le bloc à côté ; `here` : son adresse, pour l'autre langue.
fn page90(v: &View<'_>, here: &str, title_html: &str, lead_html: &str, on: bool, body: &str) -> String {
    page90_head(v, here, title_html, lead_html, on, body, "")
}

fn page90_head(v: &View<'_>, here: &str, title_html: &str, lead_html: &str, on: bool, body: &str, head: &str) -> String {
    let here = match v.appareil {
        Some(a) if here.contains('?') => format!("{here}&appareil={}", pct(a)),
        Some(a) => format!("{here}?appareil={}", pct(a)),
        None => here.to_string(),
    };
    ui::gate(v.lang, Gate { title_html, lead_html, body, on, home: &format!("/compte{}", v.q()), here: &here, head })
}

/// Le lien discret sous un formulaire.
fn small_link(href: &str, icon: &str, html: &str) -> String {
    ui::link(href, "nu", icon, html)
}

fn links(items: &[String]) -> String {
    let items: String = items.concat();
    if items.is_empty() { String::new() } else { format!("<p class=\"w-liens\">{items}</p>") }
}

const EMAIL_ATTRS: &str = "inputmode=\"email\" autocapitalize=\"off\" spellcheck=\"false\" maxlength=\"254\"";
const CODE_ATTRS: &str = "inputmode=\"numeric\" autocapitalize=\"off\" spellcheck=\"false\" pattern=\"[0-9 ]*\" maxlength=\"7\"";

fn email_field(v: &View<'_>, value: &str, autocomplete: &str, error: Option<&str>) -> String {
    ui::field(&Field { id: "email", name: "email", label: &h(v.lang, "relay.forms.emailAddress"), kind: "email", autocomplete, attrs: EMAIL_ATTRS, value, error, ..Field::default() })
}

/// Le mot de passe du compte, pour entrer ou pour confirmer. Il n'est jamais renvoyé dans une page.
fn password_field(id: &str, label_html: &str, error: Option<&str>) -> String {
    ui::field(&Field { id, name: "password", label: label_html, kind: "password", autocomplete: "current-password", attrs: "maxlength=\"256\"", error, ..Field::default() })
}

fn new_password_field(label_html: &str, help_html: &str, error: Option<&str>) -> String {
    ui::field(&Field { id: "password", name: "password", label: label_html, kind: "password", autocomplete: "new-password", attrs: "minlength=\"10\" maxlength=\"256\"", error, help: help_html, ..Field::default() })
}

fn code_field(name: &str, label_html: &str, value: &str, error: Option<&str>, focus: bool) -> String {
    ui::field(&Field { id: name, name, label: label_html, autocomplete: "one-time-code", attrs: CODE_ATTRS, value, error, short: true, focus, ..Field::default() })
}

/// Un formulaire de la 0.90 : les champs dans une grille, puis ses boutons.
fn form90(v: &View<'_>, path: &str, attrs: &str, fields: &str, after: &str) -> String {
    format!("<form method=\"post\" action=\"{path}{q}\"{attrs}>{csrf}<div>{fields}</div>{after}</form>", q = v.q(), csrf = v.csrf_field())
}

/// Un bouton seul, dans son formulaire ; `fields` : ses champs cachés.
fn button_form(v: &View<'_>, path: &str, fields: &str, button: &str) -> String {
    format!("<form class=\"seul\" method=\"post\" action=\"{path}{q}\">{csrf}{fields}{button}</form>", q = v.q(), csrf = v.csrf_field())
}

fn hidden_input(name: &str, value: &str) -> String {
    format!("<input type=\"hidden\" name=\"{name}\" value=\"{}\">", esc(value))
}

/// Le bouton qui ouvre la demande de passkey du navigateur, caché tant que `passkey.js` ne le montre pas.
fn passkey_button(v: &View<'_>, path: &str, allow: &[String], fields: &str, attrs: &str, button: &str) -> String {
    let allow = if allow.is_empty() { String::new() } else { data_attr("allow", &allow.join(",")) };
    format!(
        "<form class=\"seul\" method=\"post\" action=\"{path}{q}\" data-passkey=\"get\"{challenge}{allow}{attrs} hidden>{csrf}{fields}{button}</form>",
        q = v.q(),
        challenge = data_attr("challenge", v.challenge),
        csrf = v.csrf_field(),
    )
}

/// Le bouton « Ajouter une passkey », avec les options de la demande.
fn passkey_add(v: &View<'_>, r: &Registration, extra: &str, button: &str) -> String {
    format!(
        "<form class=\"seul\" method=\"post\" action=\"/compte/passkeys/ajouter{q}\" data-passkey=\"create\"{attrs} hidden>{csrf}{extra}{password}{button}</form>",
        q = v.q(),
        attrs = [
            data_attr("challenge", &r.challenge),
            data_attr("user-id", &r.user_id),
            data_attr("user-name", &r.user_name),
            data_attr("user-display", &r.display_name),
            data_attr("rp-name", "KyberNow"),
            data_attr("exclude", &r.exclude.join(",")),
        ]
        .concat(),
        csrf = v.csrf_field(),
        password = if r.password { format!("<div>{}</div>", password_field("password-passkey", &confirm_label(v), None)) } else { String::new() },
    )
}

fn confirm_label(v: &View<'_>) -> String {
    v.tr("Mot de passe, pour confirmer", "Password, to confirm")
}

/// Sans script, ou dans un navigateur sans WebAuthn ; `passkey.js` le cache.
fn passkey_missing(v: &View<'_>) -> String {
    format!(
        "<p class=\"w-aide\" data-passkey-none>{}</p>",
        v.tr("Ce navigateur ne permet pas de se servir d’une passkey ici.", "This browser can’t use a passkey here."),
    )
}

/// L'erreur montrée par `passkey.js` quand le navigateur refuse ou que la personne annule.
fn passkey_failed(html: &str) -> String {
    format!("<p class=\"p-err w-seul\" role=\"alert\" data-passkey-error hidden>{}<span>{html}</span></p>", ui::pic("alerte"))
}

/// La personne d'une fiche : son initiale, son nom, son adresse.
fn who(name: &str, email: &str) -> String {
    let shown = if name.trim().is_empty() { email } else { name };
    let detail = if name.trim().is_empty() { String::new() } else { format!("<small>{}</small>", esc(email)) };
    format!("{}<span>{}{detail}</span>", ui::initial(shown), esc(shown))
}

/// « Se connecter ».
/// `sso` : les fournisseurs d'identité du relais (nom, adresse de départ).
pub fn sign_in(v: &View<'_>, email: &str, notice: Option<Notice>, can_sign_up: bool, can_forgot: bool, sso: &[(String, String)]) -> String {
    let k = |key: &str| h(v.lang, key);
    let title = k("relay.forms.connexion.signInToYourAccount");
    let (top, wrong) = match notice {
        // L'adresse et le mot de passe ne vont pas ensemble : dit sous le mot de passe.
        Some(Notice::BadCredentials) => (String::new(), Some(k("relay.forms.connexion.theAddressAndThePassword"))),
        other => split_notice(v.lang, other, |_| false),
    };
    // SSO (docs/relais-prive-et-sso.md, 2) d'abord, puis la passkey (docs/comptes.md, « Pages »), puis « ou ».
    let providers: String =
        sso.iter().map(|(name, href)| ui::link(&esc(href), "gr", "", &h_with(v.lang, "relay.public.sso", &[("equipe", name)]))).collect();
    let passkey = if v.challenge.is_empty() {
        String::new()
    } else {
        format!(
            "<a class=\"bt gr\" href=\"/compte/connexion/passkey{}\" data-passkey-link hidden>{}<span>{}</span></a>",
            v.q(),
            ui::pic("passkey"),
            k("relay.forms.connexion.continueWithAPasskey")
        )
    };
    let or = |attrs: &str| format!("<p class=\"w-ou\"{attrs}><span>{}</span></p>", v.tr("ou", "or"));
    let or = match (providers.is_empty(), passkey.is_empty()) {
        (true, true) => String::new(),
        (true, false) => or(" data-passkey-or hidden"),
        _ => or(""),
    };
    let form = form90(
        v,
        "/compte/connexion",
        "",
        &format!("{}{}", email_field(v, email, "username", None), password_field("password", &k("relay.forms.password"), wrong.as_deref())),
        &ui::submit("pr gr", "", &title, ""),
    );
    let forgot = if can_forgot { small_link(&format!("/compte/oubli{}", v.q()), "", &k("relay.forms.connexion.forgottenYourPassword")) } else { String::new() };
    // Depuis une app (`?appareil=`), pas de « Créer un compte » : l'app ne crée pas de compte (App Store, 5.1.1(v)).
    let sign_up = if can_sign_up && v.appareil.is_none() {
        format!(
            "<span>{} {}</span>",
            k("relay.forms.connexion.noAccountYet"),
            small_link(&format!("/compte/inscription{}", v.q()), "", &k("relay.forms.connexion.createOne"))
        )
    } else {
        String::new()
    };
    let body = format!("{top}{providers}{passkey}{or}{form}{}", links(&[forgot, sign_up]));
    // Avec le SSO, le lien de l'autre langue garde la page entière (sinon, en `only`, il
    // repartirait chez le fournisseur).
    let here = if sso.is_empty() { "/compte/connexion".to_string() } else { format!("/compte/connexion?{PASSWORD_PAGE}=1") };
    page90(v, &here, &title, &k("relay.forms.connexion.yourComputersAreWaitingFor"), true, &body)
}

/// « Suivez votre appareil » : la demande de passkey du navigateur, lancée par `passkey.js` dès
/// l'arrivée ; `failed` : elle n'a pas abouti.
pub fn passkey_wait(v: &View<'_>, failed: bool) -> String {
    let k = |key: &str| h(v.lang, key);
    let button = |class: &str| ui::submit(class, "", &k("relay.forms.passkey.openTheRequestAgain"), "");
    let body = format!(
        "<p class=\"w-attend\" role=\"status\" data-passkey-wait{wait}>{pic}{dot}</p><p class=\"p-err w-seul\" role=\"alert\" data-passkey-error{error}>{alert}<span>{text}</span></p>{form}{missing}{links}",
        wait = if failed { " hidden" } else { "" },
        error = if failed { "" } else { " hidden" },
        pic = ui::pic("passkey"),
        dot = ui::dot("veille"),
        alert = ui::pic("alerte"),
        text = k("relay.forms.passkey.thePasskeyDidntGoThrough"),
        form = passkey_button(v, "/compte/connexion/passkey", &[], "", if failed { "" } else { " data-passkey-start" }, &button(if failed { "pr gr" } else { "gr" })),
        missing = passkey_missing(v),
        links = links(&[small_link(&format!("/compte/connexion{}&amp;{PASSWORD_PAGE}=1", v.q()), "", &k("relay.forms.passkey.useYourPassword"))]),
    );
    page90(v, "/compte/connexion/passkey", &k("relay.forms.passkey.followYourDevice"), &k("relay.forms.passkey.itIsAskingForYour"), true, &body)
}

/// Pourquoi l'inscription n'est pas ouverte ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignUp {
    Open,
    /// La page vient d'une app.
    FromApp,
    /// Pas de SMTP : l'administrateur du relais crée les comptes.
    Closed,
}

/// Ce qui ne va pas dans l'inscription : tout est dit d'un coup, chacun sous son champ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SignUpErrors {
    pub name: bool,
    pub email: bool,
    pub password: Option<Weak>,
    /// Les caractères qui manquent au mot de passe trop court.
    pub missing: usize,
    pub terms: bool,
    /// Le reste (trop d'essais), au-dessus du formulaire.
    pub other: Option<Notice>,
}

impl SignUpErrors {
    pub fn any(&self) -> bool {
        *self != SignUpErrors::default()
    }
}

/// Ce qui ne va pas dans une adresse e-mail : vide, sans sa fin (`camille@`), ou autre chose.
fn bad_email_html(lang: Lang, typed: &str) -> String {
    let typed = typed.trim();
    if typed.is_empty() {
        return t(lang, "Entrez votre adresse e-mail.", "Enter your email address.");
    }
    let end = typed.split_once('@').map(|(_, end)| end).unwrap_or("");
    if end.contains('.') && !end.ends_with('.') { Notice::BadEmail.text(lang) } else { h(lang, "relay.forms.inscription.theEndOfTheAddress") }
}

/// « Encore 3 caractères. », ou pourquoi le mot de passe est refusé.
fn weak_html(lang: Lang, weak: Weak, missing: usize) -> String {
    match (weak, missing) {
        (Weak::TooShort, 1) => t(lang, "Encore 1 caractère.", "1 more character needed."),
        (Weak::TooShort, n) if n > 1 => h_with(lang, "relay.forms.inscription.moreCharactersNeeded", &[("n", &n.to_string())]),
        (Weak::Known, _) => h(lang, "relay.forms.nouveau.thisPasswordIsTooCommon"),
        _ => weak_text(lang, weak),
    }
}

/// « Créer un compte ».
pub fn sign_up(v: &View<'_>, state: SignUp, name: &str, email: &str, errors: &SignUpErrors) -> String {
    let k = |key: &str| h(v.lang, key);
    let title = k("relay.forms.inscription.createYourAccount");
    let sign_in = links(&[format!(
        "<span>{} {}</span>",
        k("relay.forms.inscription.alreadyHaveAnAccount"),
        small_link(&format!("/compte/connexion{}", v.q()), "", &k("relay.forms.inscription.signInToYourAccount"))
    )]);
    let here = "/compte/inscription";
    let lead = match state {
        SignUp::Open => k("relay.forms.inscription.itOpensYourComputersFrom"),
        SignUp::FromApp => v.tr(
            "Les comptes se créent sur le site du relais, dans un navigateur. Revenez ensuite ici pour vous connecter.",
            "Accounts are created on the relay’s website, in a browser. Then come back here to sign in.",
        ),
        SignUp::Closed => v.tr(
            "Ce relais n’envoie pas d’e-mails : c’est son administrateur qui crée les comptes.",
            "This relay doesn’t send email: its administrator creates the accounts.",
        ),
    };
    if state != SignUp::Open {
        return page90(v, here, &title, &lead, false, &sign_in);
    }
    let name_error = errors.name.then(|| Notice::NameMissing.text(v.lang));
    let email_error = errors.email.then(|| bad_email_html(v.lang, email));
    let password_error = errors.password.map(|w| weak_html(v.lang, w, errors.missing));
    let terms_error = errors.terms.then(|| k("relay.forms.inscription.tickThisBoxToCreate"));
    // Les textes servis par le relais (crate::legal) ; la version acceptée est notée à l'inscription.
    let doc = |path: &str, key: &str| format!("<a href=\"{path}?lang={}\">{}</a>", v.lang.code(), k(key));
    let terms = fill(
        &k("relay.forms.inscription.iAcceptTheAndThe"),
        &[("c", &doc("/conditions", "relay.forms.inscription.termsOfUse")), ("p", &doc("/confidentialite", "relay.forms.inscription.privacyPolicy"))],
    );
    let fields = [
        ui::field(&Field {
            id: "name",
            name: "name",
            label: &k("relay.forms.firstNameOrNickname"),
            autocomplete: "given-name",
            attrs: "maxlength=\"80\"",
            value: name,
            error: name_error.as_deref(),
            help: &k("relay.forms.thisIsWhatPeopleYou"),
            ..Field::default()
        }),
        email_field(v, email, "email", email_error.as_deref()),
        new_password_field(&k("relay.forms.password"), &k("relay.forms.inscription.atLeast10CharactersA"), password_error.as_deref()),
        ui::check("conditions", "1", &terms, false, true, terms_error.as_deref()),
    ]
    .concat();
    let top = errors.other.as_ref().map(|n| crate::pages::notice_line(&n.text(v.lang), n.is_ok())).unwrap_or_default();
    // `novalidate` : le relais vérifie tout et répond sous chaque champ, dans la langue de la page.
    let form = form90(v, here, " novalidate", &fields, &ui::submit("pr gr", "", &k("relay.forms.inscription.createTheAccount"), ""));
    page90(v, here, &title, &lead, false, &format!("{top}{form}{sign_in}"))
}

/// « Vérifiez votre adresse » ; `change` : le champ pour changer d'adresse ; `typed` : le code, ou
/// l'adresse, à corriger.
pub fn verify(v: &View<'_>, email: &str, typed: &str, notice: Option<Notice>, change: bool) -> String {
    let k = |key: &str| h(v.lang, key);
    let title = k("relay.forms.verifier.verifyYourAddress");
    let path = "/compte/verifier";
    if change {
        let (top, wrong) = match notice {
            Some(Notice::BadEmail) => (String::new(), Some(bad_email_html(v.lang, typed))),
            other => split_notice(v.lang, other, |_| false),
        };
        let form = form90(
            v,
            path,
            " novalidate",
            &format!("{}{}", hidden_input("action", "changer"), email_field(v, typed, "email", wrong.as_deref())),
            &ui::submit("pr gr", "", &v.tr("Envoyer le code à cette adresse", "Send the code to this address"), ""),
        );
        let back = links(&[small_link(&format!("{path}{}", v.q()), "retour", &v.tr("Garder l’adresse d’avant", "Keep the previous address"))]);
        return page90(v, path, &title, "", false, &format!("{top}{form}{back}"));
    }
    let lead = ui::strong(&h_with(v.lang, "relay.forms.verifier.aSixDigitCodeHas", &[("m", &email.replace('*', "∗"))]));
    let (top, wrong) = match notice {
        Some(Notice::WrongCode) => (String::new(), Some(k("relay.forms.verifier.thisIsntTheRightCode"))),
        other => split_notice(v.lang, other, |n| *n == Notice::CodeGone),
    };
    let form = form90(
        v,
        path,
        "",
        &format!("{}{}", hidden_input("action", "code"), code_field("code", &k("relay.forms.verifier.codeReceivedByEmail"), typed, wrong.as_deref(), wrong.is_some())),
        &ui::submit("pr gr", "", &k("relay.forms.verifier.verify"), ""),
    );
    let resend = button_form(v, path, "", &ui::submit("nu", "", &k("relay.forms.verifier.sendTheEmailAgain"), "renvoyer"));
    let other = small_link(&format!("{path}{}&amp;changer=1", v.q()), "", &k("relay.forms.verifier.changeTheAddress"));
    let body = format!("{top}{form}<div class=\"w-liens\">{resend}{other}</div><p class=\"w-aide\">{}</p>", k("relay.forms.verifier.nothingReceivedLookInYour"));
    page90(v, path, &title, &lead, false, &body)
}

/// « Protégez votre compte », après l'activation.
pub fn protect(v: &View<'_>, totp_on: bool, register: Option<&Registration>) -> String {
    let k = |key: &str| h(v.lang, key);
    let done = |fr: &str, en: &str| format!("<span class=\"o-etat\">{}{}</span>", ui::dot(""), v.tr(fr, en));
    let passkey = match register {
        Some(r) if r.exclude.is_empty() => passkey_add(v, r, "", &ui::submit("pr", "", &k("relay.forms.proteger.addAPasskey"), "")),
        _ => done("Ajoutée", "Added"),
    };
    let app = if totp_on {
        done("Allumée", "On")
    } else {
        ui::link(&format!("/compte/double-authentification{}", v.q()), "", "", &k("relay.forms.proteger.useAnApp"))
    };
    let error = format!(
        "<li data-passkey-error hidden><p class=\"p-err\" role=\"alert\">{}{}</p></li>",
        ui::pic("alerte"),
        k("relay.forms.proteger.thePasskeyWasntSavedTry")
    );
    let body = format!(
        "<ul class=\"w-liste choix2\">{}{error}{}</ul>{}{}",
        ui::row(&ui::pic("passkey"), &k("relay.forms.proteger.passkey"), &k("relay.forms.proteger.yourFingerprintYourFaceOr"), &passkey),
        ui::row(&ui::pic("code"), &k("relay.forms.proteger.codeApp"), &k("relay.forms.proteger.onTopOfThePassword"), &app),
        if passkey.contains("data-passkey=") { passkey_missing(v) } else { String::new() },
        links(&[small_link(&format!("/compte{}", v.q()), "", &k("relay.forms.proteger.later"))]),
    );
    page90(v, "/compte/proteger", &k("relay.forms.proteger.protectYourAccount"), &k("relay.forms.proteger.itOpensYourComputersA"), true, &body)
}

/// « Encore une étape », à la connexion ; `recovery` : avec un code de secours ; `typed` : le code
/// refusé, laissé dans le champ pour le corriger.
pub fn code(v: &View<'_>, typed: &str, notice: Option<Notice>, recovery: bool) -> String {
    let k = |key: &str| h(v.lang, key);
    let wrong_text = if recovery { "relay.forms.codeS.thisCodeHasAlreadyBeen" } else { "relay.forms.code.thisIsntTheRightCode" };
    let (top, wrong) = match notice {
        Some(Notice::WrongCode) => (String::new(), Some(k(wrong_text))),
        other => split_notice(v.lang, other, |_| false),
    };
    let (lead, fields, other) = if recovery {
        (
            k("relay.forms.codeS.enterOneOfYourRecovery"),
            ui::field(&Field {
                id: "secours",
                name: "secours",
                label: &k("relay.forms.codeS.recoveryCode"),
                autocomplete: "one-time-code",
                attrs: "autocapitalize=\"characters\" spellcheck=\"false\" pattern=\"[A-Za-z0-9 \\-]*\" maxlength=\"12\"",
                value: typed,
                error: wrong.as_deref(),
                short: true,
                focus: true,
                ..Field::default()
            }),
            small_link(&format!("/compte/code{}", v.q()), "", &k("relay.forms.codeS.goBackToTheApp")),
        )
    } else {
        (
            k("relay.forms.code.enterTheSixDigitCode"),
            code_field("code", &k("relay.forms.code.sixDigitCode"), typed, wrong.as_deref(), true),
            small_link(&format!("/compte/code{}&amp;secours=1", v.q()), "", &k("relay.forms.code.useARecoveryCode")),
        )
    };
    // Un code de secours ouvre une fois : il ne rend pas ce navigateur de confiance.
    let trust = if recovery { String::new() } else { ui::check("confiance", "1", &k("relay.forms.code.dontAskAgainHereFor"), false, false, None) };
    let form = form90(v, "/compte/code", "", &format!("{fields}{trust}"), &ui::submit("pr gr", "", &k("relay.forms.code.continue"), ""));
    let here = if recovery { "/compte/code?secours=1" } else { "/compte/code" };
    page90(v, here, &k("relay.forms.code.oneMoreStep"), &lead, true, &format!("{top}{form}{}", links(&[other])))
}

/// L'état de « Mot de passe oublié ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Forgot {
    Form(Option<Notice>),
    /// La réponse, toujours la même.
    Sent,
    /// Pas de SMTP.
    Unavailable,
}

/// « Choisir un nouveau mot de passe » ; `email` : l'adresse tapée, si elle est à corriger.
pub fn forgot(v: &View<'_>, email: &str, state: Forgot) -> String {
    let k = |key: &str| h(v.lang, key);
    let here = "/compte/oubli";
    let back = links(&[small_link(&format!("/compte/connexion{}&amp;{PASSWORD_PAGE}=1", v.q()), "retour", &k("relay.forms.oubli.backToSignIn"))]);
    let title = k("relay.forms.oubli.chooseANewPassword");
    match state {
        Forgot::Unavailable => page90(
            v,
            here,
            &title,
            &v.tr(
                "Ce relais n’envoie pas d’e-mails : demandez à son administrateur de changer votre mot de passe.",
                "This relay doesn’t send email: ask its administrator to change your password.",
            ),
            false,
            &back,
        ),
        Forgot::Sent => page90(
            v,
            here,
            &k("relay.forms.oubliOk.checkYourEmail"),
            &k("relay.forms.oubliOk.ifAnAccountExistsAt"),
            false,
            &format!("<p class=\"w-aide\">{}</p>{back}", k("relay.forms.oubliOk.nothingReceivedLookInYour")),
        ),
        Forgot::Form(notice) => {
            let (top, wrong) = match notice {
                Some(Notice::BadEmail) => (String::new(), Some(bad_email_html(v.lang, email))),
                other => split_notice(v.lang, other, |_| false),
            };
            let form = form90(v, here, " novalidate", &email_field(v, email, "email", wrong.as_deref()), &ui::submit("pr gr", "", &k("relay.forms.oubli.sendTheLink"), ""));
            page90(v, here, &title, &k("relay.forms.oubli.enterTheAddressOfYour"), false, &format!("{top}{form}{back}"))
        }
    }
}

/// « Votre nouveau mot de passe », depuis le lien de l'e-mail ; `missing` : les caractères qui manquent.
pub fn new_password(v: &View<'_>, token: &str, notice: Option<Notice>, missing: usize) -> String {
    let k = |key: &str| h(v.lang, key);
    let (top, wrong) = match notice {
        Some(Notice::Weak(w)) => (String::new(), Some(weak_html(v.lang, w, missing))),
        other => split_notice(v.lang, other, |_| false),
    };
    let help = v.tr("10 caractères au moins.", "At least 10 characters.");
    let form = form90(
        v,
        "/compte/nouveau-mot-de-passe",
        " novalidate",
        &format!("{}{}", hidden_input("jeton", token), new_password_field(&k("relay.forms.nouveau.newPassword"), &help, wrong.as_deref())),
        &ui::submit("pr gr", "", &k("relay.forms.nouveau.changeThePassword"), ""),
    );
    // Le lien de l'autre langue ne porte pas le jeton : il mènerait à une page sans lui.
    page90(v, "/compte/oubli", &k("relay.forms.nouveau.yourNewPassword"), &k("relay.forms.nouveau.theOtherSessionsOfYour"), true, &format!("{top}{form}"))
}

/// Une page de message : un titre, un texte, un bouton. Le bloc est éteint : quelque chose n'a pas abouti.
/// `title` et `text` sont du HTML ; `link` : l'adresse (sans la langue) et son texte (HTML).
pub fn message(v: &View<'_>, here: &str, title: &str, text: &str, link: (&str, &str)) -> String {
    let sep = if link.0.contains('?') { v.q().replacen('?', "&amp;", 1) } else { v.q() };
    page90(v, here, title, text, false, &ui::link(&format!("{}{sep}", esc(link.0)), "gr", "", link.1))
}

/// Une page qui mène ailleurs (chez le fournisseur d'identité) : un rafraîchissement, et le bouton
/// si le navigateur ne le suit pas. Après un formulaire, `form-action 'self'` ne laisse pas une
/// redirection sortir du relais.
pub fn go_to(v: &View<'_>, here: &str, title: &str, help: &str, target: &str, button: &str) -> String {
    page90_head(v, here, &esc(title), &esc(help), true, &ui::link(&esc(target), "pr gr", "", &esc(button)), &refresh_to(target))
}

/// Une page d'issue, sans formulaire ; `ok` : le bloc est allumé.
pub fn done(v: &View<'_>, here: &str, title: &str, text: &str, ok: bool) -> String {
    let body = ui::link(&format!("/compte{}", v.q()), "gr", "", &v.tr("Votre compte", "Your account"));
    page90(v, here, title, text, ok, &body)
}

/// Activer l'application de codes : le QR code, la clé, le code.
pub fn totp_setup(v: &View<'_>, qr_svg: &str, secret_grouped: &str, uri: &str, password: bool, typed: &str, notice: Option<Notice>) -> String {
    let k = |key: &str| h(v.lang, key);
    let bad_password = matches!(notice, Some(Notice::BadPassword)).then(|| Notice::BadPassword.text(v.lang));
    let (top, wrong) = match notice {
        Some(Notice::WrongCode) => (String::new(), Some(k("relay.forms.appli.thisIsntTheRightCode"))),
        Some(Notice::BadPassword) => (String::new(), None),
        other => split_notice(v.lang, other, |_| false),
    };
    let password = if password { password_field("password", &confirm_label(v), bad_password.as_deref()) } else { String::new() };
    let form = form90(
        v,
        "/compte/double-authentification",
        "",
        &format!("{}{password}", code_field("code", &k("relay.forms.appli.codeShownByTheApp"), typed, wrong.as_deref(), wrong.is_some())),
        &ui::submit("pr gr", "", &k("relay.forms.appli.turnOn"), ""),
    );
    let body = format!(
        "<div class=\"w-qr petit\"><div class=\"qr\" role=\"img\" aria-label=\"{qr_label}\">{qr_svg}</div><div><p class=\"w-aide\">{by_hand}</p><p class=\"mono w-cle\">{secret}</p></div></div><p class=\"w-tactile\"><a href=\"{uri}\">{open}</a></p>{top}{form}{cancel}",
        qr_label = v.tr("QR code de l’application de codes", "QR code for the code app"),
        by_hand = k("relay.forms.appli.orEnterThisKeyBy"),
        secret = esc(secret_grouped),
        uri = esc(uri),
        open = v.tr("Ouvrir dans l’application de ce téléphone", "Open in this phone’s app"),
        cancel = links(&[small_link(&format!("/compte{}", v.q()), "", &v.tr("Annuler", "Cancel"))]),
    );
    page90(v, "/compte/double-authentification", &k("relay.forms.appli.linkYourApp"), &k("relay.forms.appli.scanThisQrCodeWith"), true, &body)
}

/// Les codes de secours, montrés une seule fois ; `fresh` : l'application vient d'être activée.
pub fn recovery_codes(v: &View<'_>, codes: &[String], notice: Option<Notice>) -> String {
    let k = |key: &str| h(v.lang, key);
    let list: String = codes.iter().map(|c| format!("<li>{}</li>", esc(&c.to_uppercase()))).collect();
    let (top, _) = split_notice(v.lang, notice, |_| false);
    let body = format!(
        "{top}<ol class=\"w-codes mono\">{list}</ol><p class=\"w-note\">{}</p>{}",
        k("relay.forms.secours.theyWontBeShownAgain"),
        ui::link(&format!("/compte{}", v.q()), "pr gr", "", &k("relay.forms.secours.iHaveSavedMyCodes")),
    );
    page90(v, "/compte", &k("relay.forms.secours.keepTheseRecoveryCodes"), &k("relay.forms.secours.ifYouLoseYourPhone"), true, &body)
}

/// « Rattacher {nom} » : à qui est l'ordinateur, puis confirmer (`/compte/rattacher`).
/// `orgs` : les familles et équipes que ce compte gère, `(identifiant, nom, détail)`.
pub fn attach(v: &View<'_>, code: &str, computer: &str, name: &str, email: &str, orgs: &[OwnerChoice]) -> String {
    let k = |key: &str| h(v.lang, key);
    let computer = if computer.is_empty() { v.tr("cet ordinateur", "this computer") } else { computer.to_string() };
    let title = h_with(v.lang, "relay.approve.link.link", &[("ordinateur", &computer)]);
    let shown = if name.trim().is_empty() { email } else { name };
    let mut cards = ui::card("proprietaire", "moi", true, &ui::initial(shown), &k("relay.approve.link.mine"), &esc(email));
    for o in orgs {
        cards.push_str(&ui::card("proprietaire", &o.id, false, &ui::pic(if o.family { "home" } else { "teams" }), &esc(&o.name), &esc(&o.detail)));
    }
    let body = format!(
        "<form method=\"post\" action=\"/compte/rattacher{q}\">{csrf}{code}<fieldset><legend>{whose}</legend><div class=\"w-cartes\">{cards}</div></fieldset><p class=\"w-aide\">{after}</p><div class=\"act\">{go}{cancel}</div></form>",
        q = v.q(),
        csrf = v.csrf_field(),
        code = hidden_input("code", code),
        whose = k("relay.approve.link.whoseComputerIsThis"),
        after = k("relay.approve.link.accessAwayFromHomeTurns"),
        go = ui::submit("pr gr", "", &k("relay.approve.link.link2"), "rattacher"),
        cancel = ui::submit("nu gr", "", &v.tr("Annuler", "Cancel"), "annuler"),
    );
    page90(v, "/compte/rattacher", &title, &k("relay.approve.link.adminIsAskingForIt"), false, &body)
}

/// Une famille ou une équipe à qui l'ordinateur peut être.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerChoice {
    pub id: String,
    pub name: String,
    pub family: bool,
    /// « Équipe · 6 personnes · 3 ordinateurs ».
    pub detail: String,
}

/// « Connecter KyberNow Link à votre compte ? » (fenêtre du système).
/// `etat` : la valeur que l'app a donnée (`?etat=`), rendue telle quelle au retour.
/// `switching` : « Changer de compte » de l'app ; « Utiliser un autre compte » passe en premier.
#[allow(clippy::too_many_arguments)]
pub fn device_consent(v: &View<'_>, device: &str, name: &str, email: &str, etat: &str, challenge: &str, switching: bool) -> String {
    let k = |key: &str| h(v.lang, key);
    let device = if device.is_empty() { v.tr("Cet appareil", "This device") } else { device.to_string() };
    let shown = if name.trim().is_empty() { email } else { name };
    let note = if switching { format!("<p class=\"w-note\">{}</p>", h_with(v.lang, "relay.approve.youAreSignedInWith", &[("personne", shown)])) } else { String::new() };
    let facts = [
        ui::fact("", &k("relay.approve.device"), &format!("{}<span>{}</span>", ui::pic("laptop"), esc(&device))),
        ui::fact("", &k("relay.approve.fromWhere"), &format!("{}<span>{}</span>", ui::dot(""), k("relay.approve.theBrowserOnThisDevice"))),
        ui::fact("", &k("relay.approve.account"), &who(name, email)),
    ]
    .concat();
    let button = |class: &str, key: &str, action: &str| ui::submit(class, "", &k(key), action);
    let other = |class: &str| button(class, "relay.approve.useAnotherAccount", "autre");
    let cancel = ui::submit("nu", "", &v.tr("Annuler", "Cancel"), "annuler");
    let (buttons, last) = if switching {
        (format!("{}{}", other("pr gr"), button("gr", "relay.approve.connectThisDevice", "connecter")), cancel)
    } else {
        (format!("{}{}", button("pr gr", "relay.approve.connectThisDevice", "connecter"), button("gr", "relay.approve.itIsntMe", "annuler")), other("nu"))
    };
    let body = format!(
        "{note}<dl class=\"w-fiche\">{facts}</dl><p class=\"w-aide\">{can}</p><form class=\"actes\" method=\"post\" action=\"/compte/connecter-appareil{q}\">{csrf}{etat}{challenge}<div class=\"act\">{buttons}</div><p class=\"w-liens\">{last}</p></form>",
        can = k("relay.approve.itWillBeAbleTo"),
        q = v.q(),
        csrf = v.csrf_field(),
        etat = hidden_input("etat", etat),
        challenge = if challenge.is_empty() { String::new() } else { hidden_input("code_challenge", challenge) },
    );
    page90(v, "/compte/connecter-appareil", &k("relay.approve.app.connectKybernowLinkToYour"), "", false, &body)
}

/// Le retour vers l'app (`kybernow://compte?code=…`) : la page y renvoie
/// d'elle-même, et un bouton le fait si le navigateur ne suit pas.
pub fn device_return(v: &View<'_>, target: &str, connected: bool) -> String {
    let (title, lead) = if connected {
        (h(v.lang, "relay.approve.fait.allDone"), v.tr("KyberNow Link est connecté à votre compte.", "KyberNow Link is connected to your account."))
    } else {
        (h(v.lang, "relay.approve.refused.theDeviceIsntConnected"), v.tr("Connexion annulée : votre compte n’a pas été touché.", "Sign-in cancelled: your account hasn’t been touched."))
    };
    let body = ui::link(&esc(target), "pr gr", "", &h(v.lang, "relay.pages.sanscpt.goBackToKybernowLink"));
    // Sans script : un rafraîchissement vers le schéma de l'app.
    page90_head(v, "/compte/connecter-appareil", &title, &lead, connected, &body, &refresh_to(target))
}

/// `/tv` : le code affiché sur l'écran de l'appareil.
pub fn tv_entry(v: &View<'_>, typed: &str, notice: Option<Notice>) -> String {
    let k = |key: &str| h(v.lang, key);
    let (top, wrong) = match notice {
        Some(Notice::WrongCode) => (String::new(), Some(k("relay.approve.tvcode.noDeviceIsWaitingWith"))),
        other => split_notice(v.lang, other, |_| false),
    };
    let field = ui::field(&Field {
        id: "code",
        name: "code",
        label: &k("relay.approve.tvcode.eightCharacterCode"),
        attrs: "autocapitalize=\"characters\" spellcheck=\"false\" maxlength=\"12\"",
        value: &typed.to_uppercase(),
        error: wrong.as_deref(),
        short: true,
        focus: wrong.is_some(),
        ..Field::default()
    });
    // En GET vers la page d'approbation : rien n'est changé avant « Connecter cet appareil ».
    let body = format!(
        "{top}<form method=\"get\" action=\"/compte/appareil\">{lang}<div>{field}</div>{go}</form>",
        lang = hidden_input("lang", v.lang.code()),
        go = ui::submit("pr gr", "", &v.tr("Continuer", "Continue"), ""),
    );
    page90(v, "/tv", &k("relay.approve.tvcode.connectADevice"), &k("relay.approve.tvcode.enterTheCodeShownOn"), false, &body)
}

/// D'où vient la demande d'un appareil, vue par le relais.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedFrom {
    /// Le même réseau que la personne qui approuve ; sinon, l'adresse de l'appareil.
    pub other_network: Option<String>,
    /// Il y a combien de temps (secondes).
    pub ago: i64,
}

/// « il y a 40 s », « 6 min » : une durée courte.
fn short_ago(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < 60 { format!("{secs}\u{A0}s") } else { format!("{}\u{A0}min", secs / 60) }
}

/// « Connecter {appareil} à votre compte ? » (code d'un téléviseur) ; `from` : inconnu, la ligne n'est pas là.
pub fn tv_approve(v: &View<'_>, code: &str, device: &str, name: &str, email: &str, from: Option<&AskedFrom>) -> String {
    let k = |key: &str| h(v.lang, key);
    let device = if device.is_empty() { v.tr("cet appareil", "this device") } else { device.to_string() };
    let far = from.is_some_and(|f| f.other_network.is_some());
    let mut facts = ui::fact("w-gr", &k("relay.approve.codeShownOnItsScreen"), &ui::tiles(code));
    facts.push_str(&ui::fact("", &k("relay.approve.device"), &format!("{}<span>{}</span>", ui::pic("tv"), esc(&device))));
    if let Some(f) = from {
        let ago = short_ago(f.ago);
        let (class, dot, text) = match &f.other_network {
            Some(ip) => ("al", "alerte", h_with(v.lang, "relay.approve.aDifferentNetworkFromYours", &[("adresseIp", ip), ("duree", &ago)])),
            None => ("", "", h_with(v.lang, "relay.approve.theSameNetworkAsYou", &[("duree", &ago)])),
        };
        facts.push_str(&ui::fact(class, &k("relay.approve.fromWhere"), &format!("{}<span>{text}</span>", ui::dot(dot))));
    }
    facts.push_str(&ui::fact("", &k("relay.approve.account"), &who(name, email)));
    // D'un autre réseau, le refus passe en premier : ce code a pu être envoyé par quelqu'un.
    let help = if far {
        format!("<div class=\"w-alerte\" role=\"alert\">{}<p>{}</p></div>", ui::pic("alerte"), k("relay.approve.thisDeviceIsntNearYou"))
    } else {
        format!("<p class=\"w-aide\">{}</p>", k("relay.approve.itWillBeAbleTo"))
    };
    let yes = |class: &str| ui::submit(class, "", &k("relay.approve.connectThisDevice"), "connecter");
    let no = |class: &str| ui::submit(class, "", &k("relay.approve.itIsntMe"), "refuser");
    let buttons = if far { format!("{}{}", no("pr gr"), yes("gr")) } else { format!("{}{}", yes("pr gr"), no("gr")) };
    let body = format!(
        "<dl class=\"w-fiche\">{facts}</dl>{help}<form class=\"actes\" method=\"post\" action=\"/compte/appareil{q}\">{csrf}{code}<div class=\"act\">{buttons}</div></form>",
        q = v.q(),
        csrf = v.csrf_field(),
        code = hidden_input("code", code),
    );
    page90(v, "/tv", &h_with(v.lang, "relay.approve.tv.connectToYourAccount", &[("appareil", &device)]), "", false, &body)
}

/// Après la réponse : « C'est fait », ou « L'appareil n'est pas connecté ».
pub fn tv_answered(v: &View<'_>, device: &str, yes: bool) -> String {
    let device = if device.is_empty() { v.tr("L’appareil", "The device") } else { device.to_string() };
    let (title, lead) = if yes {
        (h(v.lang, "relay.approve.fait.allDone"), h_with(v.lang, "relay.approve.fait.nowShowsYourComputersYou", &[("appareil", &device)]))
    } else {
        (h(v.lang, "relay.approve.refused.theDeviceIsntConnected"), h(v.lang, "relay.approve.refused.itsCodeNoLongerWorks"))
    };
    let body = ui::link(&format!("/compte{}#appareils", v.q()), "gr", "", &h(v.lang, "relay.approve.viewYourDevices"));
    page90(v, "/tv", &title, &lead, false, &body)
}

/// Ce que la suppression du compte entraîne, montré avant de confirmer.
#[derive(Debug, Clone, Default)]
pub struct Leaving {
    /// Ses ordinateurs, qui seront détachés.
    pub computers: Vec<String>,
    /// Ceux qui ne pourront plus les ouvrir.
    pub people: Vec<String>,
    /// Les familles et équipes dont il est propriétaire, et ce qu'elles deviennent.
    pub orgs: Vec<(String, OrgFate)>,
}

/// Ce que devient une famille ou une équipe quand un de ses propriétaires supprime son compte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrgFate {
    /// Un autre propriétaire reste.
    Kept(String),
    /// Il en était le seul propriétaire : cette personne le devient.
    Passed(String),
    /// Il en était le seul membre : elle est effacée, avec ces ordinateurs.
    Erased(Vec<String>),
}

/// « A, B et C », échappé.
pub fn names_html(lang: Lang, names: &[String]) -> String {
    let names: Vec<String> = names.iter().map(|n| esc(n)).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), t(lang, "et", "and")),
    }
}

/// « Supprimer votre compte ? » : confirmer avec une passkey (`allow` : celles du compte), ou avec le
/// mot de passe (`password`).
pub fn delete_account(v: &View<'_>, allow: &[String], leaving: &Leaving, password: bool, notice: Option<Notice>) -> String {
    let k = |key: &str| h(v.lang, key);
    let q = v.q();
    let fr = v.lang == Lang::Fr;
    let mut items = Vec::new();
    if !leaving.computers.is_empty() {
        let list = names_html(v.lang, &leaving.computers);
        let one = leaving.computers.len() == 1;
        items.push(match (fr, one) {
            (true, true) => format!("{list} est détaché. Les appareils ajoutés par code gardent leur accès."),
            (true, false) => format!("{list} sont détachés. Les appareils ajoutés par code gardent leur accès."),
            (false, true) => format!("{list} is unlinked. Devices added with a code keep their access."),
            (false, false) => format!("{list} are unlinked. Devices added with a code keep their access."),
        });
    }
    if !leaving.people.is_empty() {
        let list = names_html(v.lang, &leaving.people);
        let (one, last) = (leaving.people.len() == 1, leaving.computers.len() == 1);
        items.push(match (fr, one, last) {
            (true, true, true) => format!("{list} ne pourra plus l’ouvrir."),
            (true, true, false) => format!("{list} ne pourra plus les ouvrir."),
            (true, false, true) => format!("{list} ne pourront plus l’ouvrir."),
            (true, false, false) => format!("{list} ne pourront plus les ouvrir."),
            (false, _, true) => format!("{list} will no longer be able to open it."),
            (false, _, false) => format!("{list} will no longer be able to open them."),
        });
    }
    for (org, fate) in &leaving.orgs {
        let name = esc(org);
        items.push(match fate {
            OrgFate::Kept(owner) => h_with(v.lang, "relay.space.deleteAccount.3", &[("equipe", org), ("personne", owner)]),
            OrgFate::Passed(heir) if fr => format!("{name} garde ses ordinateurs\u{202F}: {} en devient propriétaire.", esc(heir)),
            OrgFate::Passed(heir) => format!("{name} keeps its computers: {} becomes its owner.", esc(heir)),
            OrgFate::Erased(computers) if computers.is_empty() && fr => format!("{name} est effacée\u{202F}: vous en êtes le seul membre."),
            OrgFate::Erased(computers) if computers.is_empty() => format!("{name} is erased: you are its only member."),
            OrgFate::Erased(computers) if fr => format!("{name} est effacée avec {}\u{202F}: vous en êtes le seul membre.", names_html(v.lang, computers)),
            OrgFate::Erased(computers) => format!("{name} is erased along with {}: you are its only member.", names_html(v.lang, computers)),
        });
    }
    let items: String = items.iter().map(|i| format!("<li>{i}</li>")).collect();
    let items = if items.is_empty() { String::new() } else { format!("<ul class=\"w-puce\">{items}</ul>") };
    let keep = ui::link(&format!("/compte{q}"), "pr gr", "", &k("relay.space.deleteAccount.keepMyAccount"));
    let export = button_form(v, "/compte/export", "", &ui::submit("nu", "telecharger", &k("relay.space.deleteAccount.downloadMyDataFirst"), ""));
    let with_password = |class: &str| ui::link(&format!("/compte/supprimer{q}&amp;{PASSWORD_PAGE}=1"), class, "", &k("relay.forms.passkey.useYourPassword"));
    let (top, wrong) = split_notice(v.lang, notice, |n| *n == Notice::BadPassword);
    let action = if password || allow.is_empty() || v.challenge.is_empty() {
        let form = form90(
            v,
            "/compte/supprimer",
            "",
            &format!("{}{}", hidden_input("action", "password"), password_field("password", &confirm_label(v), wrong.as_deref())),
            &format!("<div class=\"act\">{keep}{}</div>", ui::submit("gr", "", &v.tr("Supprimer définitivement", "Delete permanently"), "")),
        );
        form.to_string()
    } else {
        format!(
            "<div class=\"act\">{keep}{passkey}</div><p class=\"p-err w-seul\" role=\"alert\" data-passkey-error hidden>{alert}<span>{failed} {other}</span></p><div class=\"w-liens\" data-passkey-none>{other_plain}</div>",
            passkey = passkey_button(v, "/compte/supprimer", allow, &hidden_input("action", "passkey"), "", &ui::submit("gr", "passkey", &k("relay.space.deleteAccount.confirmWithAPasskey"), "")),
            alert = ui::pic("alerte"),
            failed = k("relay.forms.passkey.thePasskeyDidntGoThrough"),
            other = with_password("nu"),
            other_plain = with_password("nu"),
        )
    };
    let body = format!("{top}{items}{action}<div class=\"w-liens\">{export}</div>");
    page90(v, "/compte/supprimer", &k("relay.space.deleteAccount.deleteYourAccount"), &k("relay.space.deleteAccount.theAccountItsPasskeysAnd"), false, &body)
}

// --- Lot 1b : passkeys, données du compte ---------------------------------------

/// Un attribut `data-…` échappé.
fn data_attr(name: &str, value: &str) -> String {
    format!(" data-{name}=\"{}\"", esc(value))
}

/// Le message montré par `passkey.js` quand le navigateur refuse ou que l'on annule.
fn passkey_error(v: &View<'_>) -> String {
    format!(
        "<p class=\"notice passkey-error\" role=\"alert\" hidden>{}</p>",
        v.tr("La passkey n’a pas abouti : réessayez, ou utilisez votre mot de passe.", "The passkey didn’t go through: try again, or use your password.")
    )
}

/// Dit, sans script ou sans WebAuthn, que le navigateur ne sait pas faire de passkey ; `passkey.js` le cache.
fn passkey_unsupported(v: &View<'_>) -> String {
    format!(
        "<p class=\"hint\" data-passkey-none>{}</p>",
        v.tr(
            "Ce navigateur ne permet pas d’ajouter une passkey ici (scripts coupés ou WebAuthn absent).",
            "This browser can’t add a passkey here (scripts off or no WebAuthn).",
        )
    )
}

/// Le formulaire « Ajouter une passkey » (`navigator.credentials.create()`), caché sans script.
fn passkey_create_form(v: &View<'_>, r: &Registration, class: &str) -> String {
    passkey_create_form_with(v, r, class, "")
}

/// Le même, avec des champs de plus (`suite` : où revenir après l'ajout).
fn passkey_create_form_with(v: &View<'_>, r: &Registration, class: &str, extra: &str) -> String {
    format!(
        "<form method=\"post\" action=\"/compte/passkeys/ajouter{q}\" class=\"acct-inline\" data-passkey=\"create\"{attrs} hidden>\n{csrf}\n{extra}<button class=\"{class}\" type=\"submit\">{label}</button>\n{error}\n</form>",
        q = v.q(),
        attrs = [
            data_attr("challenge", &r.challenge),
            data_attr("user-id", &r.user_id),
            data_attr("user-name", &r.user_name),
            data_attr("user-display", &r.display_name),
            data_attr("rp-name", "KyberNow"),
            data_attr("exclude", &r.exclude.join(",")),
        ]
        .concat(),
        csrf = v.csrf_field(),
        extra = if r.password { format!("{extra}{}\n", field(&v.tr("Mot de passe, pour confirmer", "Password, to confirm"), &password_input("password-passkey", "current-password"))) } else { extra.to_string() },
        label = v.tr("Ajouter une passkey", "Add a passkey"),
        error = passkey_error(v),
    )
}

/// La partie « Passkeys » de la page du compte.
/// « Lier à {fournisseur} » / « Délier », dans « Sécurité » (docs/relais-prive-et-sso.md, 6).
fn sso_html(v: &View<'_>, a: &AccountView) -> String {
    a.sso
        .iter()
        .map(|p| {
            let name = esc(&p.name);
            let (text, action, label) = if p.linked {
                (
                    match v.lang {
                        Lang::Fr => t(v.lang, &format!("Lié : vous pouvez vous connecter avec {name}."), ""),
                        Lang::En => format!("Linked: you can sign in with {name}."),
                    },
                    "/compte/sso/delier",
                    v.tr("Délier", "Unlink"),
                )
            } else {
                (
                    match v.lang {
                        Lang::Fr => t(v.lang, &format!("Pas lié. Liez votre identité {name} pour vous connecter avec, même si son adresse est une autre."), ""),
                        Lang::En => format!("Not linked. Link your {name} identity to sign in with it, even if its address is a different one."),
                    },
                    "/compte/sso/lier",
                    match v.lang {
                        Lang::Fr => t(v.lang, &format!("Lier à {name}"), ""),
                        Lang::En => format!("Link to {name}"),
                    },
                )
            };
            let class = if p.linked { "btn btn-ghost btn-sm" } else { "btn kn-primary btn-sm" };
            let form = v.form(action, "acct-inline", &format!("<input type=\"hidden\" name=\"p\" value=\"{}\">\n<button class=\"{class}\" type=\"submit\">{label}</button>", p.index));
            format!(
                "<div class=\"row\">{icon}<div class=\"ka-row-main\"><b>{name}</b><small>{text}</small></div><div class=\"acts\">{form}</div></div>\n",
                icon = console::ic("key"),
            )
        })
        .collect()
}

fn passkeys_html(v: &View<'_>, a: &AccountView) -> String {
    let tr = |f: &str, e: &str| v.tr(f, e);
    let add = match &a.register {
        Some(r) => passkey_create_form(v, r, "btn kn-primary btn-sm"),
        None => format!("<span class=\"ka-pill ka-pill-off\">{}</span>", tr("20 au plus", "20 at most")),
    };
    let summary = if a.passkeys.is_empty() {
        tr("Aucune. Une passkey remplace le mot de passe et vaut double authentification.", "None. A passkey replaces the password and counts as two-factor authentication.")
    } else {
        tr("Elles remplacent le mot de passe et valent double authentification.", "They replace the password and count as two-factor authentication.")
    };
    let list: String = a
        .passkeys
        .iter()
        .map(|p| {
            let added = date(v.lang, p.created_at);
            let when = match (v.lang, p.seen_at) {
                (Lang::Fr, Some(seen)) => format!("Ajoutée le {added}, utilisée le {}", date(v.lang, seen)),
                (Lang::Fr, None) => format!("Ajoutée le {added}, jamais utilisée"),
                (Lang::En, Some(seen)) => format!("Added {added}, last used {}", date(v.lang, seen)),
                (Lang::En, None) => format!("Added {added}, never used"),
            };
            let id = format!("<input type=\"hidden\" name=\"id\" value=\"{}\">", p.id);
            let rename = format!(
                "<details class=\"acct-rename\"><summary class=\"btn btn-ghost btn-sm\">{label}</summary>\n{form}\n</details>",
                label = tr("Renommer", "Rename"),
                form = v.form(
                    "/compte/passkeys/renommer",
                    "acct-inline",
                    &format!(
                        "{id}\n<input name=\"name\" maxlength=\"60\" value=\"{name}\" aria-label=\"{aria}\" required>\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{ok}</button>",
                        name = esc(&p.name),
                        aria = tr("Nom de la passkey", "Passkey name"),
                        ok = tr("Enregistrer", "Save"),
                    ),
                ),
            );
            let remove = v.form(
                "/compte/passkeys/retirer",
                "acct-inline",
                &format!("{id}\n<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{}</button>", tr("Retirer", "Remove")),
            );
            format!("<div class=\"row ka-row-sub\"><span class=\"ka-lead-space\"></span><div class=\"ka-row-main\"><b>{}</b><small>{when}</small></div><div class=\"acts\">{rename}{remove}</div></div>\n", esc(&p.name))
        })
        .collect();
    format!(
        "<div class=\"row\">{icon}<div class=\"ka-row-main\"><b>{name}</b><small>{summary}</small>{none}</div><div class=\"acts\">{add}</div></div>\n{list}",
        icon = console::ic("key"),
        name = tr("Passkeys", "Passkeys"),
        none = if a.register.is_some() { passkey_unsupported(v) } else { String::new() },
    )
}

/// La partie « Vos données » de la page du compte : l'export, la suppression.
fn data_html(v: &View<'_>) -> String {
    let tr = |f: &str, e: &str| v.tr(f, e);
    format!(
        "<section class=\"ka-section\">\n<div class=\"ka-section-head\"><h2>{h}</h2></div>\n<div class=\"ka-list\">\n<div class=\"row\">{i_log}<div class=\"ka-row-main\"><b>{export}</b><small>{export_text}</small></div><div class=\"acts\">{export_form}</div></div>\n<div class=\"row\">{i_close}<div class=\"ka-row-main\"><b>{delete}</b><small>{delete_text}</small></div><div class=\"acts\"><a class=\"btn btn-danger btn-sm\" href=\"/compte/supprimer{q}\">{delete_btn}</a></div></div>\n</div>\n</section>\n",
        i_log = console::ic("log"),
        i_close = console::ic("close"),
        h = tr("Vos données", "Your data"),
        export = tr("Exporter mes données", "Export my data"),
        export_text = tr("Un fichier JSON : le compte, la sécurité, les sessions, le journal.", "A JSON file: the account, security, sessions, log."),
        export_form = v.form(
            "/compte/export",
            "acct-inline",
            &format!("<button class=\"btn btn-ghost btn-sm\" type=\"submit\">{}</button>", tr("Exporter", "Export")),
        ),
        delete = tr("Supprimer le compte", "Delete the account"),
        delete_text = tr("Le compte et ses données sont effacés.", "The account and its data are erased."),
        q = v.q(),
        delete_btn = tr("Supprimer…", "Delete…"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn registration() -> Registration {
        Registration {
            challenge: "defi-ajout".into(),
            user_id: "dXNlcg".into(),
            user_name: "ana@exemple.org".into(),
            display_name: "Ana \"<b>".into(),
            exclude: vec!["Y3JlZA".into()],
            password: true,
        }
    }

    fn all(lang: Lang, appareil: Option<&str>) -> Vec<(&'static str, String)> {
        let v = View { lang, csrf: "jeton-csrf", appareil, challenge: "defi" };
        let account_view = AccountView {
            email: "ana@exemple.org".into(),
            name: "Ana <b>".into(),
            totp_on: true,
            recovery_left: 1,
            sessions: vec![
                SessionView { id: 1, device: "Firefox, Windows".into(), created_at: 1_700_000_000, seen_at: 1_700_000_000, current: true },
                SessionView { id: 2, device: "Safari, iPhone".into(), created_at: 1_700_000_000, seen_at: 1_700_100_000, current: false },
            ],
            computers: vec![ComputerView { id: "st1".into(), name: "PC du <salon>".into(), attached_at: 1_700_000_000, online: true }],
            devices: vec![
                DeviceView { id: 3, name: "Apple TV".into(), tv: true, created_at: 1_700_000_000, seen_at: 1_700_000_000 },
                DeviceView { id: 4, name: "iPad de Léa".into(), tv: false, created_at: 1_700_000_000, seen_at: 1_700_600_000 },
            ],
            passkeys: vec![
                PasskeyView { id: 7, name: "Chrome, Mac <i>".into(), created_at: 1_700_000_000, seen_at: None },
                PasskeyView { id: 8, name: "Clé USB".into(), created_at: 1_700_000_000, seen_at: Some(1_700_100_000) },
            ],
            register: Some(registration()),
            orgs: vec![("org_abc".into(), "Les Lignes <Claires>".into())],
            now: 1_700_604_000,
            sso: vec![SsoView { index: 0, name: "Hôtel <Les Lignes>".into(), linked: true }, SsoView { index: 1, name: "Authentik".into(), linked: false }],
            sso_session: false,
        };
        let leaving = Leaving {
            computers: vec!["PC du <salon>".into(), "Portable".into()],
            people: vec!["Léa".into()],
            orgs: vec![
                ("Les Lignes <Claires>".into(), OrgFate::Kept("Hugo <b>".into())),
                ("Atelier <b>".into(), OrgFate::Passed("Léa <b>".into())),
                ("Famille Martin".into(), OrgFate::Erased(vec!["PC <du> salon".into(), "Portable".into()])),
                ("Équipe vide".into(), OrgFate::Erased(Vec::new())),
            ],
        };
        let mut pages = vec![
            ("connexion", sign_in(&v, "ana@exemple.org", Some(Notice::BadCredentials), true, true, &[])),
            ("connexion/sso", sign_in(&v, "", Some(Notice::UseSso), true, true, &[("Hôtel Les Lignes".into(), "/compte/sso/0?lang=fr".into())])),
            ("connexion/limite", sign_in(&v, "", Some(Notice::TooMany(15)), true, false, &[])),
            ("inscription", sign_up(&v, SignUp::Open, "Ana", "", &SignUpErrors { password: Some(Weak::Known), terms: true, ..SignUpErrors::default() })),
            ("inscription/app", sign_up(&v, SignUp::FromApp, "", "", &SignUpErrors::default())),
            ("inscription/fermee", sign_up(&v, SignUp::Closed, "", "", &SignUpErrors::default())),
            ("verifier", verify(&v, "ana@exemple.org", "", Some(Notice::Resent), false)),
            ("verifier/changer", verify(&v, "ana@exemple.org", "", None, true)),
            ("proteger", protect(&v, false, Some(&Registration { exclude: vec![], ..registration() }))),
            ("proteger/passkey", protect(&v, true, Some(&registration()))),
            ("supprimer", delete_account(&v, &["Y3JlZA".into()], &leaving, false, None)),
            ("supprimer/mot-de-passe", delete_account(&v, &["Y3JlZA".into()], &leaving, true, Some(Notice::BadPassword))),
            ("supprimer/sans-passkey", delete_account(&v, &[], &Leaving::default(), false, None)),
            ("code", code(&v, "12<3", Some(Notice::WrongCode), false)),
            ("code/secours", code(&v, "", None, true)),
            ("oubli", forgot(&v, "ana@", Forgot::Form(None))),
            ("oubli/envoye", forgot(&v, "ana@", Forgot::Sent)),
            ("oubli/indisponible", forgot(&v, "ana@", Forgot::Unavailable)),
            ("nouveau", new_password(&v, "jeton", Some(Notice::Weak(Weak::TooShort)), 1)),
            ("compte", account(&v, &account_view, &console::tests::shell(), Some(Notice::TotpOn))),
            ("compte/sans-2fa", account(&v, &AccountView { totp_on: false, passkeys: vec![], register: None, ..account_view.clone() }, &console::tests::shell(), None)),
            ("2fa", totp_setup(&v, "<svg></svg>", "GEZD GNBV", "otpauth://totp/x", true, "", Some(Notice::WrongCode))),
            ("secours", recovery_codes(&v, &["abcd-efgh".into()], None)),
            ("message", message(&v, "/compte/verifier", "Titre", "Texte.", ("/compte/connexion", "Lien"))),
            ("rattacher", attach(&v, "code", "PC du salon", "Ana", "ana@exemple.org", &[])),
            ("rattacher/organisation", attach(&v, "code", "PC du salon", "Ana", "ana@exemple.org", &[OwnerChoice { id: "org_abc".into(), name: "Les Lignes <Claires>".into(), family: false, detail: "Équipe".into() }])),
            ("rattache", done(&v, "/compte/rattacher", "Titre", "Texte.", true)),
            ("passkey", passkey_wait(&v, false)),
            ("passkey/refusee", passkey_wait(&v, true)),
            ("appareil", device_consent(&v, "iPad de Léa", "Ana <b>", "ana@exemple.org", "etat-1", "", false)),
            ("appareil/changer", device_consent(&v, "iPad de Léa", "Ana <b>", "ana@exemple.org", "etat-1", "", true)),
            ("tv", tv_entry(&v, "", Some(Notice::WrongCode))),
            ("tv/approuver", tv_approve(&v, "BCDF-GHJK", "Apple TV du salon", "Ana <b>", "ana@exemple.org", None)),
            ("tv/approuver-loin", tv_approve(&v, "BCDF-GHJK", "Télé <b>", "", "ana@exemple.org", Some(&AskedFrom { other_network: Some("192.0.2.7".into()), ago: 125 }))),
            ("tv/fait", tv_answered(&v, "Télé <b>", true)),
            ("tv/refuse", tv_answered(&v, "", false)),
        ];
        for n in [
            Notice::FormExpired,
            Notice::CodeGone,
            Notice::BadEmail,
            Notice::NameMissing,
            Notice::PasswordChanged,
            Notice::Verified,
            Notice::BadPassword,
            Notice::UnverifiedNoMail,
            Notice::TotpOff,
            Notice::SessionClosed,
            Notice::StationDetached,
            Notice::DeviceClosed,
            Notice::Weak(Weak::TooLong),
            Notice::Weak(Weak::LikeEmail),
            Notice::TermsMissing,
            Notice::PasskeyFailed,
            Notice::PasskeyAdded,
            Notice::PasskeyRenamed,
            Notice::PasskeyRemoved,
            Notice::PersonAdded,
            Notice::InviteSent,
            Notice::AccessChanged,
            Notice::AccessRemoved,
            Notice::NoRights,
            Notice::BadDate,
            Notice::NeedTwoFactor,
            Notice::NotAllowed,
            Notice::OrgCreated,
            Notice::OrgRenamed,
            Notice::OrgNameMissing,
            Notice::MemberAdded,
            Notice::RoleChanged,
            Notice::MemberRemoved,
            Notice::InviteCancelled,
            Notice::LastOwner,
            Notice::OrgLeft,
            Notice::GroupCreated,
            Notice::GroupTaken,
            Notice::GroupDeleted,
            Notice::GroupChanged,
            Notice::TokenRevoked,
            Notice::BadNumber,
            Notice::LinkRevoked,
            Notice::TooManyLinks,
            Notice::LinkAccepted,
            Notice::AccessUpdated("Léa <b>".into()),
            Notice::AlreadyMember("Paul".into()),
            Notice::InviteResent("lea@exemple.fr".into()),
            Notice::ResentTooSoon,
            Notice::Moved("PC".into(), "L’atelier".into()),
            Notice::NotManager("L’atelier".into()),
        ] {
            pages.push(("avis", sign_in(&v, "", Some(n), true, true, &[])));
        }
        pages.extend(console::tests::all(&v));
        pages
    }

    /// Écrit toutes les pages et les fichiers du relais dans `KN_PAGES_DIR`, pour les regarder dans
    /// un navigateur sans relais (`python3 -m http.server`) : `KN_PAGES_DIR=… cargo test ecrire_les_pages -- --ignored`.
    #[test]
    fn une_adresse_fausse_dit_pourquoi_et_prend_le_curseur() {
        assert!(bad_email_html(Lang::Fr, " ").contains("Entrez votre adresse e-mail."));
        for typed in ["camille", "camille@", "camille@exemple", "camille@exemple."] {
            assert!(bad_email_html(Lang::Fr, typed).contains("Il manque la fin de l’adresse"), "{typed}");
        }
        assert!(bad_email_html(Lang::Fr, "a b@exemple.org").contains("ne semble pas valide"));
        let v = View { lang: Lang::Fr, csrf: "c", appareil: None, challenge: "" };
        let errors = SignUpErrors { email: true, terms: true, ..SignUpErrors::default() };
        let page = sign_up(&v, SignUp::Open, "Ana", "camille@", &errors);
        assert_eq!(page.matches(" autofocus").count(), 1);
        assert!(page.split("id=\"email\"").nth(1).unwrap().split('>').next().unwrap().contains("autofocus"));
        assert_eq!(page.matches("role=\"alert\"").count(), 2);
        assert!(!sign_up(&v, SignUp::Open, "", "", &SignUpErrors::default()).contains("autofocus"));
        // Le code refusé : le curseur y est une fois, pas deux.
        assert_eq!(code(&v, "123456", Some(Notice::WrongCode), false).matches(" autofocus").count(), 1);
        assert!(verify(&v, "a@exemple.org", "camille@", Some(Notice::BadEmail), true).contains("value=\"camille@\""));
    }

    #[test]
    #[ignore]
    fn ecrire_les_pages() {
        let dir = std::path::PathBuf::from(std::env::var("KN_PAGES_DIR").expect("KN_PAGES_DIR"));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        for name in assets::NAMES {
            std::fs::write(dir.join("assets").join(name), assets::get(name).unwrap().body).unwrap();
        }
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in all(lang, None) {
                let file = format!("{}-{}.html", name.replace('/', "-"), lang.code());
                std::fs::write(dir.join(file), page).unwrap();
            }
        }
    }

    #[test]
    fn typographie_francaise_et_pas_de_tiret_cadratin() {
        for (name, page) in all(Lang::Fr, None) {
            let text = text_of(&page);
            for bad in [" :", " ;", " !", " ?", "« ", " »"] {
                assert!(!text.contains(bad), "{name} : « {bad} » dans le texte : {:?}", text.find(bad).map(|i| text[i.saturating_sub(80)..].chars().take(120).collect::<String>()).unwrap_or_default());
            }
        }
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in all(lang, None) {
                assert!(!page.contains('\u{2014}'), "{name} : tiret cadratin");
            }
        }
        assert!(sign_in(&View { lang: Lang::Fr, csrf: "", appareil: None, challenge: "" }, "", None, true, true, &[]).contains("Mot de passe oublié\u{202F}?"));
    }

    #[test]
    fn rien_qui_charge_du_dehors_et_deux_scripts_au_plus() {
        let script = format!("<script src=\"{}\" defer></script>", assets::url("passkey.js"));
        for lang in [Lang::Fr, Lang::En] {
            for (name, page) in all(lang, None) {
                // Le seul script : celui des passkeys, servi par le relais, là où il y a une passkey.
                // Et celui du fuseau (REL-29), là où une date de fin l'attend.
                let tz = format!("<script src=\"{}\" defer></script>", assets::url("tz.js"));
                let page_without = page.replace(&script, "").replace(&tz, "");
                assert_eq!(page.contains(&script), page.contains("data-passkey=\"") || page.contains(" data-passkey-link"), "{name} : script des passkeys");
                assert_eq!(page.contains(&tz), page.contains(" data-tz"), "{name} : script du fuseau");
                for bad in ["<script", "<iframe", "style=", "onclick=", "onload=", "analytics", "javascript:"] {
                    assert!(!page_without.contains(bad), "{name} : {bad}");
                }
                for part in page.split("src=\"").skip(1).chain(page.split("<link ").skip(1).map(|l| l.split("href=\"").nth(1).unwrap_or(""))) {
                    assert!(part.starts_with('/'), "{name} : ressource hors du relais");
                }
                // Seule exception : « Ouvrir sur le réseau », vers l'adresse d'Admin sur le réseau de l'ordinateur.
                // Et le lien d'accès tout juste créé, montré une seule fois pour être copié.
                assert!(!page.contains("https://") || name == "admin-reseau" || name == "personnes/lien-cree", "{name} : adresse absolue");
                // Chaque formulaire est en POST, avec son jeton CSRF et la langue (sauf `/tv`, en GET, qui ne change rien).
                for form in page.split("<form ").skip(1).filter(|f| !f.starts_with("method=\"get\" action=\"/compte/appareil\"")) {
                    assert!(form[..form.find('>').unwrap()].contains("method=\"post\""), "{name} : formulaire en GET");
                    assert!(form.contains(&format!("?lang={}", lang.code())), "{name} : langue du formulaire");
                    assert!(form.contains(r#"name="csrf" value="jeton-csrf""#), "{name} : jeton CSRF");
                }
                assert!(page.contains(&format!("<html lang=\"{}\"", lang.code())));
            }
        }
    }

    #[test]
    fn textes_echappes() {
        let page = all(Lang::Fr, None).into_iter().find(|(n, _)| *n == "compte").unwrap().1;
        assert!(page.contains("Ana &lt;b&gt;") && !page.contains("Ana <b>"));
        assert!(page.contains("1 code de secours restant<"));
        assert!(page.contains("Cette session") && page.contains(r#"name="id" value="2""#));
        assert!(!page.contains(r#"name="id" value="1""#), "pas de « Fermer » pour la session en cours");
        assert_eq!(esc(r#"<a href="x">'&"#), "&lt;a href=&quot;x&quot;&gt;&#39;&amp;");
    }

    #[test]
    fn depuis_une_app_pas_d_inscription() {
        let v = View { lang: Lang::Fr, csrf: "c", appareil: Some("abc"), challenge: "" };
        let page = sign_in(&v, "", None, true, true, &[]);
        assert!(!page.contains("En créer un"));
        assert!(page.contains("action=\"/compte/connexion?lang=fr&appareil=abc\""));
        assert!(sign_in(&View { appareil: None, ..v }, "", None, true, true, &[]).contains("En créer un"));
        assert!(!sign_in(&View { appareil: None, ..v }, "", None, false, true, &[]).contains("En créer un"), "sans SMTP, pas d’inscription");
        let refused = sign_up(&v, SignUp::FromApp, "", "", &SignUpErrors::default());
        assert!(refused.contains("dans un navigateur") && !refused.contains("<form"));
    }

    #[test]
    fn passkeys_cachees_sans_script() {
        let pages = all(Lang::Fr, None);
        let get = |n: &str| pages.iter().find(|(name, _)| *name == n).unwrap().1.clone();
        // Chaque formulaire de passkey est caché (le script le montre), avec son message d'erreur caché.
        for (name, page) in &pages {
            for form in page.split("<form ").skip(1).filter(|f| f.contains("data-passkey=\"")) {
                let tag = &form[..form.find('>').unwrap()];
                assert!(tag.ends_with(" hidden"), "{name} : formulaire de passkey visible sans script");
            }
        }
        // Connexion : la passkey d'abord, avec le défi ; sans défi, pas de passkey.
        let sign_in_page = get("connexion");
        assert!(sign_in_page.find("Continuer avec une passkey").unwrap() < sign_in_page.find("name=\"password\"").unwrap());
        assert!(sign_in_page.contains(r#"href="/compte/connexion/passkey?lang=fr" data-passkey-link hidden"#));
        assert!(get("passkey").contains(r#"action="/compte/connexion/passkey?lang=fr" data-passkey="get" data-challenge="defi" data-passkey-start hidden"#));
        assert!(!sign_in(&View { lang: Lang::Fr, csrf: "c", appareil: None, challenge: "" }, "", None, true, true, &[]).contains("passkey"));
        // Ajout : les options échappées, les passkeys déjà là exclues.
        let account_page = get("compte");
        assert!(account_page.contains(r#"data-passkey="create" data-challenge="defi-ajout" data-user-id="dXNlcg" data-user-name="ana@exemple.org" data-user-display="Ana &quot;&lt;b&gt;" data-rp-name="KyberNow" data-exclude="Y3JlZA" hidden"#));
        assert!(account_page.contains("Chrome, Mac &lt;i&gt;") && account_page.contains("jamais utilisée"));
        assert!(account_page.contains(r#"name="id" value="7""#) && account_page.contains("/compte/passkeys/retirer?lang=fr"));
        assert!(account_page.contains("Exporter mes données") && account_page.contains("/compte/supprimer?lang=fr"));
        assert!(!get("compte/sans-2fa").contains("data-passkey"), "maximum atteint : pas d’ajout");
        // Protéger : la passkey conseillée, avant la double authentification ; « Ajoutée » s'il y en a une.
        let protect_page = get("proteger");
        assert!(protect_page.find("Ajouter une passkey").unwrap() < protect_page.find("Utiliser une application").unwrap());
        assert!(protect_page.contains("data-passkey=\"create\""));
        assert!(!get("proteger/passkey").contains("data-passkey=\"") && get("proteger/passkey").contains("Ajoutée"));
        // Supprimer : par passkey (celles du compte seulement) ou par mot de passe.
        let delete_page = get("supprimer");
        assert!(delete_page.contains(r#"data-passkey="get" data-challenge="defi" data-allow="Y3JlZA" hidden"#));
        assert!(delete_page.contains(r#"name="action" value="passkey""#) && delete_page.contains("/compte/supprimer?lang=fr&amp;motdepasse=1"));
        for by_password in [get("supprimer/sans-passkey"), get("supprimer/mot-de-passe")] {
            assert!(by_password.contains(r#"name="action" value="password""#) && !by_password.contains("data-passkey"));
        }
        // Ce qui part avec le compte, les noms échappés.
        assert!(delete_page.contains("PC du &lt;salon&gt; et Portable sont détachés.") && delete_page.contains("Léa ne pourra plus les ouvrir."));
        assert!(delete_page.contains("Hugo &lt;b&gt; en est aussi propriétaire") && delete_page.contains("Atelier &lt;b&gt; garde ses ordinateurs\u{202F}: Léa &lt;b&gt; en devient propriétaire.")
                && delete_page.contains("Famille Martin est effacée avec PC &lt;du&gt; salon et Portable\u{202F}: vous en êtes le seul membre.")
                && delete_page.contains("Équipe vide est effacée\u{202F}: vous en êtes le seul membre."));
        // Inscription : la case des conditions, avec leurs liens (la version est en tête de chaque texte).
        let sign_up_page = get("inscription");
        assert!(sign_up_page.contains(r#"name="conditions" value="1" required"#));
        assert!(sign_up_page.contains("/conditions?lang=fr") && sign_up_page.contains("/confidentialite?lang=fr"));
    }

    #[test]
    fn ordinateurs_appareils_et_retour_vers_l_app() {
        let pages = all(Lang::Fr, None);
        let get = |n: &str| pages.iter().find(|(name, _)| *name == n).unwrap().1.clone();
        // Les ordinateurs sont sur « Ordinateurs » (l'espace du compte), « Détacher » sur la page de chacun.
        let computers = get("ordinateurs");
        assert!(computers.contains("PC du &lt;salon&gt;") && computers.contains("En ligne") && computers.contains("/compte/ordinateur?lang=fr&amp;id=st1"));
        let computer = get("personnes");
        assert!(computer.contains("action=\"/compte/ordinateurs/detacher?lang=fr\"") && computer.contains(r#"name="id" value="st1""#));
        let page = get("compte");
        assert!(page.contains("Appareils connectés") && page.contains("connecté par un code le"));
        // « Utilisé il y a {durée} » et l'aide des 90 jours (docs/comptes.md, « Sessions »).
        assert!(page.contains("Utilisé il y a 1 heure") && page.contains("Utilisé il y a 6 jours"), "{page}");
        assert!(page.contains("Un appareil qui ne sert pas pendant 90 jours est déconnecté."));
        assert_eq!(duration_words(Lang::Fr, 30), "moins d’une minute");
        assert_eq!(duration_words(Lang::En, 2 * 86_400 + 5), "2 days");
        assert_eq!(duration_words(Lang::Fr, 3 * 60), "3 minutes");
        let v = View { lang: Lang::Fr, csrf: "c", appareil: Some("iPad de Léa"), challenge: "" };
        let consent = device_consent(&v, "iPad de Léa", "Ana <b>", "ana@exemple.org", "etat-1", "", false);
        assert!(consent.contains("Connecter KyberNow Link à votre compte\u{202F}?") && consent.contains("<span>iPad de Léa</span>"));
        assert!(consent.contains("action=\"/compte/connecter-appareil?lang=fr&appareil=iPad%20de%20L%C3%A9a\""));
        let back = device_return(&v, "kybernow://compte?code=abc&etat=x\"y", true);
        assert!(back.contains("<meta http-equiv=\"refresh\" content=\"0;url=kybernow://compte?code=abc&amp;etat=x&quot;y\">"));
        assert!(back.contains("href=\"kybernow://compte?code=abc&amp;etat=x&quot;y\""));
        let tv = tv_approve(&View { appareil: None, ..v }, "BCDF-GHJK", "Apple TV du salon", "Ana", "ana@exemple.org", None);
        assert!(tv.contains("Connecter Apple TV du salon à votre compte\u{202F}?") && tv.contains("Ce n’est pas moi") && tv.contains("BCDF-GHJK"));
        assert_eq!(pct("a b/é"), "a%20b%2F%C3%A9");
    }

    #[test]
    fn dates() {
        assert_eq!(date(Lang::Fr, 0), "01/01/1970");
        assert_eq!(date(Lang::Fr, 1_795_392_000), "23/11/2026");
        assert_eq!(date(Lang::En, 1_795_392_000), "Nov 23, 2026");
        assert_eq!(date(Lang::Fr, 951_782_400), "29/02/2000");
    }
}
