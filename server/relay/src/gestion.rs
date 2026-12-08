//! `/gestion` : la page du gestionnaire du relais. Onglet « Appareils » d'un
//! relais à appareils approuvés (docs/relais-prive-et-sso.md, 3) : les demandes
//! en attente, les appareils acceptés et refusés ; « Accepter », « Refuser »,
//! « Retirer ». Onglet « Comptes » d'un relais à comptes
//! (docs/relais-prive-et-sso.md, 6) : la liste, « Suspendre », « Reprendre »,
//! « Supprimer » (confirmé). Entrée par le mot de passe du gestionnaire
//! (`[access] password_file`, `config/gestion` par défaut), ou, avec les
//! comptes, par un compte de `[access] managers` connecté dans ce navigateur.
//! Sans script ; formulaires du même site, jeton CSRF signé.

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ring::{digest, hmac};

use crate::accounts::Accounts;
use crate::accounts::pages::esc;
use crate::approval::{Approvals, Status};
use crate::config::AccessConfig;
use crate::pages::{Lang, simple, t};

pub const COOKIE: &str = "__Host-kn_gestion";
/// Une session de gestion : 12 heures.
const SESSION_SECS: i64 = 12 * 3600;
/// 10 mots de passe faux par adresse et par quart d'heure.
const ATTEMPTS: u32 = 10;
const ATTEMPTS_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Le mot de passe par défaut, s'il existe.
const DEFAULT_PASSWORD_FILE: &str = "/config/gestion";

pub struct Request<'a> {
    pub post: bool,
    pub path: &'a str,
    /// La requête de l'adresse (`?supprimer=…`, `?avis=…`).
    pub query: &'a [(String, String)],
    pub form: &'a [(String, String)],
    pub cookies: &'a [(String, String)],
    pub ip: IpAddr,
    pub lang: Lang,
    pub cross_site: bool,
    pub now: i64,
}

#[derive(Debug, Default)]
pub struct Reply {
    pub status: u16,
    pub html: Option<String>,
    pub location: Option<String>,
    pub cookies: Vec<String>,
}

pub struct Gestion {
    key: hmac::Key,
    attempts: Mutex<HashMap<IpAddr, (u32, Instant)>>,
}

impl Gestion {
    pub fn new() -> Gestion {
        let rng = ring::rand::SystemRandom::new();
        Gestion { key: hmac::Key::generate(hmac::HMAC_SHA256, &rng).expect("clé"), attempts: Mutex::new(HashMap::new()) }
    }

    /// Celle du relais (une clé par lancement : les sessions de gestion ne survivent pas à un redémarrage).
    pub fn global() -> &'static Gestion {
        static G: OnceLock<Gestion> = OnceLock::new();
        G.get_or_init(Gestion::new)
    }

    fn sign(&self, data: &str) -> String {
        crate::accounts::b64(hmac::sign(&self.key, data.as_bytes()).as_ref())
    }

    fn check(&self, data: &str, sig: &str) -> bool {
        crate::accounts::ct_eq(self.sign(data).as_bytes(), sig.as_bytes())
    }

    /// Le gestionnaire de cette requête : « mot de passe », ou l'adresse d'un compte de `managers`.
    fn who(&self, req: &Request<'_>, cfg: &AccessConfig, accounts: Option<&Accounts>) -> Option<String> {
        let cookie = |name: &str| req.cookies.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        if let Some(v) = cookie(COOKIE)
            && let Some((exp, sig)) = v.split_once('.')
            && exp.parse::<i64>().is_ok_and(|e| e > req.now)
            && self.check(&format!("gestion:{exp}"), sig)
        {
            return Some(String::new());
        }
        let accounts = accounts?;
        if cfg.managers.is_empty() {
            return None;
        }
        let email = accounts.session_email(cookie(crate::accounts::web::SESSION_COOKIE)?)?;
        cfg.managers.iter().any(|m| m.eq_ignore_ascii_case(&email)).then_some(email)
    }

    fn csrf(&self, req: &Request<'_>) -> String {
        let base = req.cookies.iter().find(|(k, _)| k == COOKIE || k == crate::accounts::web::SESSION_COOKIE).map(|(_, v)| v.as_str()).unwrap_or("");
        self.sign(&format!("csrf:{base}"))
    }

    fn csrf_ok(&self, req: &Request<'_>, sent: &str) -> bool {
        let base = req.cookies.iter().find(|(k, _)| k == COOKIE || k == crate::accounts::web::SESSION_COOKIE).map(|(_, v)| v.as_str()).unwrap_or("");
        self.check(&format!("csrf:{base}"), sent)
    }

    fn password_file(cfg: &AccessConfig) -> PathBuf {
        cfg.password_file.clone().unwrap_or_else(|| PathBuf::from(DEFAULT_PASSWORD_FILE))
    }

    fn password_ok(&self, cfg: &AccessConfig, typed: &str) -> bool {
        let Ok(expected) = std::fs::read_to_string(Self::password_file(cfg)) else { return false };
        let expected = expected.trim();
        if expected.is_empty() {
            return false;
        }
        let a = digest::digest(&digest::SHA256, typed.as_bytes());
        let b = digest::digest(&digest::SHA256, expected.as_bytes());
        crate::accounts::ct_eq(a.as_ref(), b.as_ref())
    }

    fn limited(&self, ip: IpAddr) -> bool {
        let mut m = self.attempts.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, (_, since)| since.elapsed() < ATTEMPTS_WINDOW);
        m.get(&ip).is_some_and(|(n, _)| *n >= ATTEMPTS)
    }

    fn failed(&self, ip: IpAddr) {
        let mut m = self.attempts.lock().unwrap_or_else(|e| e.into_inner());
        let e = m.entry(ip).or_insert((0, Instant::now()));
        e.0 += 1;
    }

    /// `approvals` : le relais a les appareils approuvés (onglet « Appareils ») ; `accounts` : il a les
    /// comptes (onglet « Comptes »).
    pub fn handle(&self, req: &Request<'_>, cfg: &AccessConfig, approvals: Option<&Approvals>, accounts: Option<&Accounts>) -> Reply {
        let lang = req.lang;
        let q = format!("?lang={}", lang.code());
        let tabs = Tabs { devices: approvals.is_some(), accounts: accounts.is_some() };
        let home = if tabs.devices { "/gestion" } else { "/gestion/comptes" };
        let redirect = |cookies: Vec<String>| Reply { status: 303, location: Some(format!("{home}{q}")), cookies, ..Reply::default() };
        if req.post && req.cross_site {
            return page(403, lang, &t(lang, "Formulaire refusé", "Form refused"), "");
        }
        match (req.path.trim_end_matches('/'), req.post) {
            ("/gestion/connexion", true) => {
                if self.limited(req.ip) {
                    return login(lang, &q, tabs, Some(&t(lang, "Trop d'essais : réessayez dans un quart d'heure.", "Too many attempts: try again in a quarter of an hour.")), 429);
                }
                let typed = req.form.iter().find(|(k, _)| k == "password").map(|(_, v)| v.as_str()).unwrap_or("");
                if !self.password_ok(cfg, typed) {
                    self.failed(req.ip);
                    tracing::warn!(ip = %req.ip, "gestion : mot de passe refusé");
                    return login(lang, &q, tabs, Some(&t(lang, "Mot de passe incorrect.", "Wrong password.")), 200);
                }
                let exp = req.now + SESSION_SECS;
                let value = format!("{exp}.{}", self.sign(&format!("gestion:{exp}")));
                tracing::info!(ip = %req.ip, "gestion : connexion par mot de passe");
                redirect(vec![format!("{COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECS}")])
            }
            ("/gestion/deconnexion", true) => redirect(vec![format!("{COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0")]),
            ("/gestion/comptes", post) if accounts.is_some() => {
                let Some(who) = self.who(req, cfg, accounts) else {
                    return login(lang, &q, tabs, None, 200);
                };
                let accounts = accounts.expect("vérifié");
                let field = |k: &str| req.form.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
                if post {
                    if !self.csrf_ok(req, field("csrf")) {
                        return page(403, lang, &t(lang, "Formulaire refusé", "Form refused"), "");
                    }
                    let email = field("email");
                    let by = if who.is_empty() { "mot de passe" } else { who.as_str() };
                    // Un gestionnaire ne se ferme pas la porte : ni suspendre ni supprimer son propre compte ici.
                    if !who.is_empty() && email.eq_ignore_ascii_case(&who) {
                        let back = Reply { status: 303, location: Some(format!("/gestion/comptes{q}&avis=soi")), ..Reply::default() };
                        return back;
                    }
                    let done = match field("action") {
                        "suspendre" => accounts.suspend(email, true).map(|_| "suspendu"),
                        "reprendre" => accounts.suspend(email, false).map(|_| "repris"),
                        "supprimer" => accounts.erase_by_email(email).map(|_| "supprime"),
                        _ => Ok(""),
                    };
                    let notice = match done {
                        Ok(n) => {
                            tracing::info!(action = field("action"), par = by, "gestion des comptes");
                            n
                        }
                        Err(e) => {
                            tracing::warn!("gestion des comptes : {e:#}");
                            "erreur"
                        }
                    };
                    return Reply { status: 303, location: Some(format!("/gestion/comptes{q}&avis={notice}")), ..Reply::default() };
                }
                let query = |k: &str| req.query.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
                let list = match accounts.db().all_accounts() {
                    Ok(list) => list,
                    Err(e) => {
                        tracing::warn!("gestion : {e:#}");
                        return page(500, lang, &t(lang, "Comptes", "Accounts"), &format!("<p>{}</p>", t(lang, "La base des comptes ne répond pas.", "The account database isn't answering.")));
                    }
                };
                // « Supprimer » : une page de confirmation d'abord.
                if let Some(email) = query("supprimer")
                    && let Some((a, _)) = list.iter().find(|(a, _)| a.email == email)
                {
                    return confirm_delete(lang, &q, tabs, a, &self.csrf(req));
                }
                account_list(lang, &q, tabs, &list, &self.csrf(req), &who, query("avis").unwrap_or(""), req.now)
            }
            ("/gestion", _) if approvals.is_none() => redirect(Vec::new()),
            ("/gestion", post) => {
                let approvals = approvals.expect("vérifié");
                let Some(who) = self.who(req, cfg, accounts) else {
                    return login(lang, &q, tabs, None, 200);
                };
                if post {
                    let field = |k: &str| req.form.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
                    if !self.csrf_ok(req, field("csrf")) {
                        return page(403, lang, &t(lang, "Formulaire refusé", "Form refused"), "");
                    }
                    let Some(code) = kybernow_tunnel::device::normalize_code(field("code")) else { return redirect(Vec::new()) };
                    let done = match field("action") {
                        "accepter" => approvals.decide(&code, Status::Accepted, req.now),
                        "refuser" => approvals.decide(&code, Status::Denied, req.now),
                        "retirer" => approvals.remove(&code),
                        _ => Ok(false),
                    };
                    match done {
                        Ok(_) => tracing::info!(appareil = %code, action = field("action"), par = if who.is_empty() { "mot de passe" } else { who.as_str() }, "gestion"),
                        Err(e) => tracing::warn!("gestion : {e:#}"),
                    }
                    return redirect(Vec::new());
                }
                match approvals.list() {
                    Ok(list) => listing(lang, &q, tabs, &list, &self.csrf(req), !who.is_empty(), req.now),
                    Err(e) => {
                        tracing::warn!("gestion : {e:#}");
                        page(500, lang, &t(lang, "Appareils", "Devices"), &format!("<p>{}</p>", t(lang, "La base des appareils ne répond pas.", "The device database isn't answering.")))
                    }
                }
            }
            _ => Reply { status: 404, html: Some(crate::pages::not_found(lang)), ..Reply::default() },
        }
    }
}

impl Default for Gestion {
    fn default() -> Self {
        Gestion::new()
    }
}

/// Les onglets de la page : « Appareils » (appareils approuvés), « Comptes » (comptes du relais).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tabs {
    devices: bool,
    accounts: bool,
}

impl Tabs {
    /// La barre des onglets, s'il y en a deux.
    fn nav(self, lang: Lang, q: &str, here: &str) -> String {
        if !(self.devices && self.accounts) {
            return String::new();
        }
        let tab = |path: &str, label: String| {
            let current = if path == here { " aria-current=\"page\"" } else { "" };
            format!("<a class=\"btn btn-ghost\" href=\"{path}{q}\"{current}>{}</a>", esc(&label))
        };
        format!(
            "<nav class=\"tabs\">{} {}</nav>\n",
            tab("/gestion", t(lang, "Appareils", "Devices")),
            tab("/gestion/comptes", t(lang, "Comptes", "Accounts"))
        )
    }
}

fn page(status: u16, lang: Lang, title: &str, body: &str) -> Reply {
    page_at(status, lang, title, "/gestion", body)
}

fn page_at(status: u16, lang: Lang, title: &str, here: &str, body: &str) -> Reply {
    Reply { status, html: Some(simple(lang, title, here, &format!("<h1>{}</h1>\n{body}", esc(title)))), ..Reply::default() }
}

fn login(lang: Lang, q: &str, tabs: Tabs, notice: Option<&str>, status: u16) -> Reply {
    let title = if tabs.devices { t(lang, "Appareils du relais", "Relay devices") } else { t(lang, "Comptes du relais", "Relay accounts") };
    let notice = notice.map(|n| format!("<p class=\"notice\">{}</p>\n", esc(n))).unwrap_or_default();
    let body = format!(
        "<p>{help}</p>\n{notice}<form method=\"post\" action=\"/gestion/connexion{q}\">\n<label>{label}<br><input type=\"password\" name=\"password\" autocomplete=\"current-password\" required autofocus></label>\n<p><button class=\"btn kn-primary\" type=\"submit\">{go}</button></p>\n</form>",
        help = if tabs.devices {
            t(
                lang,
                "Ce relais accepte seulement les appareils que son gestionnaire a acceptés. Entrez le mot de passe du gestionnaire.",
                "This relay only accepts the devices its manager has accepted. Enter the manager's password.",
            )
        } else {
            t(lang, "Cette page sert au gestionnaire du relais. Entrez le mot de passe du gestionnaire.", "This page is for the relay's manager. Enter the manager's password.")
        },
        label = t(lang, "Mot de passe du gestionnaire", "Manager's password"),
        go = t(lang, "Continuer", "Continue"),
    );
    page(status, lang, &title, &body)
}

fn listing(lang: Lang, q: &str, tabs: Tabs, list: &[crate::approval::Device], csrf: &str, by_account: bool, now: i64) -> Reply {
    let title = t(lang, "Appareils du relais", "Relay devices");
    let section = |status: Status, heading: &str, empty: &str, actions: &[(&str, &str)]| {
        let rows: String = list
            .iter()
            .filter(|d| d.status == status)
            .map(|d| {
                let kind = if d.kind == "station" { t(lang, "Station", "Station") } else { t(lang, "App", "App") };
                let name = if d.name.is_empty() { String::new() } else { format!(" · {}", esc(&d.name)) };
                let version = if d.version.is_empty() { String::new() } else { format!(" · {}", esc(&d.version)) };
                let buttons: String = actions
                    .iter()
                    .map(|(action, label)| {
                        format!(
                            "<form method=\"post\" action=\"/gestion{q}\" style=\"display:inline\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"code\" value=\"{code}\"><button class=\"btn {class}\" type=\"submit\" name=\"action\" value=\"{action}\">{label}</button></form> ",
                            code = esc(&d.code),
                            class = if *action == "accepter" { "kn-primary" } else { "btn-ghost" },
                            label = esc(label),
                        )
                    })
                    .collect();
                format!(
                    "<li><p><b class=\"mono\">{code}</b> — {kind}{name}{version}<br><small>{seen} · {ip}</small></p>\n<p>{buttons}</p></li>\n",
                    code = esc(&d.code),
                    seen = esc(&seen(lang, d.last_seen, now)),
                    ip = esc(&d.ip),
                )
            })
            .collect();
        let rows = if rows.is_empty() { format!("<p class=\"help\">{}</p>", esc(empty)) } else { format!("<ul class=\"plain\">\n{rows}</ul>") };
        format!("<h2>{}</h2>\n{rows}\n", esc(heading))
    };
    let accept = t(lang, "Accepter", "Accept");
    let deny = t(lang, "Refuser", "Refuse");
    let remove = t(lang, "Retirer", "Remove");
    let body = format!(
        "{nav}<p>{help}</p>\n{pending}{accepted}{denied}{out}",
        nav = tabs.nav(lang, q, "/gestion"),
        help = t(
            lang,
            "Chaque app et chaque Station donne son code à sa première connexion (« Code de l'appareil »). Comparez-le avec celui qu'affiche l'appareil avant d'accepter. Retirer un appareil l'oublie : il redemandera.",
            "Each app and each Station gives its code on its first connection (“Device code”). Compare it with the one the device shows before accepting. Removing a device forgets it: it will ask again.",
        ),
        pending = section(Status::Pending, &t(lang, "En attente", "Waiting"), &t(lang, "Aucune demande.", "No request."), &[("accepter", &accept), ("refuser", &deny)]),
        accepted = section(Status::Accepted, &t(lang, "Acceptés", "Accepted"), &t(lang, "Aucun appareil accepté.", "No accepted device."), &[("refuser", &deny), ("retirer", &remove)]),
        denied = section(Status::Denied, &t(lang, "Refusés", "Refused"), &t(lang, "Aucun appareil refusé.", "No refused device."), &[("accepter", &accept), ("retirer", &remove)]),
        out = sign_out(lang, q, by_account),
    );
    page(200, lang, &title, &body)
}

/// « Se déconnecter » de la session par mot de passe (un compte de `managers` se déconnecte dans son espace).
fn sign_out(lang: Lang, q: &str, by_account: bool) -> String {
    if by_account {
        return String::new();
    }
    format!(
        "<form method=\"post\" action=\"/gestion/deconnexion{q}\"><button class=\"btn btn-ghost\" type=\"submit\">{}</button></form>",
        t(lang, "Se déconnecter", "Sign out")
    )
}

/// Un formulaire d'une action sur un compte.
fn account_form(q: &str, csrf: &str, email: &str, action: &str, label: &str, primary: bool) -> String {
    format!(
        "<form method=\"post\" action=\"/gestion/comptes{q}\" style=\"display:inline\"><input type=\"hidden\" name=\"csrf\" value=\"{csrf}\"><input type=\"hidden\" name=\"email\" value=\"{email}\"><button class=\"btn {class}\" type=\"submit\" name=\"action\" value=\"{action}\">{label}</button></form> ",
        csrf = esc(csrf),
        email = esc(email),
        class = if primary { "kn-primary" } else { "btn-ghost" },
        label = esc(label),
    )
}

/// L'onglet « Comptes » : nom, adresse, SSO ou non, dernière connexion ; « Suspendre », « Reprendre », « Supprimer ».
#[allow(clippy::too_many_arguments)]
fn account_list(lang: Lang, q: &str, tabs: Tabs, list: &[(crate::accounts::store::Account, bool)], csrf: &str, who: &str, notice: &str, now: i64) -> Reply {
    let title = t(lang, "Comptes du relais", "Relay accounts");
    let notice = match notice {
        "suspendu" => t(lang, "Compte suspendu : ses sessions sont fermées.", "Account suspended: its sessions are closed."),
        "repris" => t(lang, "Compte réactivé : il peut se reconnecter.", "Account turned back on: it can sign in again."),
        "supprime" => t(lang, "Compte supprimé.", "Account deleted."),
        "soi" => t(lang, "Vous ne pouvez pas suspendre ni supprimer votre propre compte ici.", "You can't suspend or delete your own account here."),
        "erreur" => t(lang, "Ce compte n'a pas changé : réessayez.", "This account didn't change: try again."),
        _ => String::new(),
    };
    let notice = if notice.is_empty() { notice } else { format!("<p class=\"notice\" role=\"status\">{}</p>\n", esc(&notice)) };
    let rows: String = list
        .iter()
        .map(|(a, sso)| {
            let name = if a.name.is_empty() { String::new() } else { format!("<b>{}</b> · ", esc(&a.name)) };
            let how = if *sso { t(lang, "SSO", "SSO") } else { t(lang, "Mot de passe ou passkey", "Password or passkey") };
            let last = match a.signed_in_at {
                Some(at) => last_sign_in(lang, at, now),
                None => t(lang, "Jamais connecté", "Never signed in"),
            };
            let state = if a.suspended() { format!(" · <b>{}</b>", t(lang, "Suspendu", "Suspended")) } else { String::new() };
            let mine = !who.is_empty() && a.email.eq_ignore_ascii_case(who);
            let actions = if mine {
                format!("<small>{}</small>", t(lang, "Votre compte", "Your account"))
            } else {
                let toggle = if a.suspended() {
                    account_form(q, csrf, &a.email, "reprendre", &t(lang, "Reprendre", "Turn back on"), true)
                } else {
                    account_form(q, csrf, &a.email, "suspendre", &t(lang, "Suspendre", "Suspend"), false)
                };
                format!(
                    "{toggle}<a class=\"btn btn-ghost\" href=\"/gestion/comptes{q}&amp;supprimer={email}\">{delete}</a>",
                    email = esc(&crate::accounts::pages::pct(&a.email)),
                    delete = t(lang, "Supprimer…", "Delete…"),
                )
            };
            format!(
                "<li><p>{name}<span class=\"mono\">{email}</span>{state}<br><small>{how} · {last}</small></p>\n<p>{actions}</p></li>\n",
                email = esc(&a.email),
                how = esc(&how),
                last = esc(&last),
            )
        })
        .collect();
    let rows = if rows.is_empty() { format!("<p class=\"help\">{}</p>", t(lang, "Aucun compte.", "No account.")) } else { format!("<ul class=\"plain\">\n{rows}</ul>") };
    let body = format!(
        "{nav}<p>{help}</p>\n{notice}{rows}\n{out}",
        nav = tabs.nav(lang, q, "/gestion/comptes"),
        help = esc(&t(
            lang,
            "Suspendre un compte ferme ses sessions (navigateurs et apps) et refuse ses connexions ; ses ordinateurs et ses droits restent, « Reprendre » le rouvre. Supprimer efface le compte et ses données, comme « Supprimer le compte » de la personne.",
            "Suspending an account closes its sessions (browsers and apps) and refuses its sign-ins; its computers and rights stay, “Turn back on” reopens it. Deleting erases the account and its data, like the person's own “Delete account”.",
        )),
        out = sign_out(lang, q, !who.is_empty()),
    );
    page_at(200, lang, &title, "/gestion/comptes", &body)
}

/// « Supprimer le compte {adresse} ? » : ce qui part, puis le bouton.
fn confirm_delete(lang: Lang, q: &str, tabs: Tabs, a: &crate::accounts::store::Account, csrf: &str) -> Reply {
    let title = t(lang, "Supprimer ce compte ?", "Delete this account?");
    let body = format!(
        "{nav}<p><span class=\"mono\">{email}</span></p>\n<p>{help}</p>\n<p>{delete}<a class=\"btn btn-ghost\" href=\"/gestion/comptes{q}\">{cancel}</a></p>",
        nav = tabs.nav(lang, q, "/gestion/comptes"),
        email = esc(&a.email),
        help = esc(&t(
            lang,
            "Le compte, ses sessions, ses passkeys, ses appareils connectés et son journal sont effacés ; ses ordinateurs sont détachés. La personne reçoit l'e-mail « Compte supprimé ». On ne revient pas en arrière : pour couper l'accès sans rien effacer, suspendez-le plutôt.",
            "The account, its sessions, passkeys, connected devices and log are erased; its computers are detached. The person gets the “Account deleted” email. There's no going back: to cut access without erasing anything, suspend it instead.",
        )),
        delete = account_form(q, csrf, &a.email, "supprimer", &t(lang, "Supprimer définitivement", "Delete for good"), true),
        cancel = t(lang, "Annuler", "Cancel"),
    );
    page_at(200, lang, &title, "/gestion/comptes", &body)
}

/// « Connecté il y a 5 min » / « Connecté le 02/12/2026 ».
fn last_sign_in(lang: Lang, at: i64, now: i64) -> String {
    let ago = (now - at).max(0);
    match (lang, ago) {
        (Lang::Fr, a) if a < 3600 => format!("Connecté il y a {} min", (a / 60).max(1)),
        (Lang::En, a) if a < 3600 => format!("Signed in {} min ago", (a / 60).max(1)),
        (Lang::Fr, a) if a < 86_400 => format!("Connecté il y a {} h", a / 3600),
        (Lang::En, a) if a < 86_400 => format!("Signed in {} h ago", a / 3600),
        (Lang::Fr, _) => format!("Connecté le {}", crate::accounts::pages::date(lang, at)),
        (Lang::En, _) => format!("Signed in on {}", crate::accounts::pages::date(lang, at)),
    }
}

/// « Vu il y a 5 min » / « Vu le 02/12/2026 ».
fn seen(lang: Lang, at: i64, now: i64) -> String {
    let ago = (now - at).max(0);
    match (lang, ago) {
        (Lang::Fr, a) if a < 60 => "Vu à l'instant".into(),
        (Lang::En, a) if a < 60 => "Seen just now".into(),
        (Lang::Fr, a) if a < 3600 => format!("Vu il y a {} min", a / 60),
        (Lang::En, a) if a < 3600 => format!("Seen {} min ago", a / 60),
        (Lang::Fr, a) if a < 86_400 => format!("Vu il y a {} h", a / 3600),
        (Lang::En, a) if a < 86_400 => format!("Seen {} h ago", a / 3600),
        (Lang::Fr, _) => format!("Vu le {}", crate::accounts::pages::date(lang, at)),
        (Lang::En, _) => format!("Seen on {}", crate::accounts::pages::date(lang, at)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::approval::{Arrival, Kind};

    fn req<'a>(post: bool, path: &'a str, form: &'a [(String, String)], cookies: &'a [(String, String)]) -> Request<'a> {
        Request { post, path, query: &[], form, cookies, ip: "192.0.2.1".parse().unwrap(), lang: Lang::Fr, cross_site: false, now: 1000 }
    }

    fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
        p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn mot_de_passe_puis_decisions() {
        let dir = std::env::temp_dir().join(format!("kn-gestion-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pw = dir.join("gestion");
        std::fs::write(&pw, "cheval agrafe\n").unwrap();
        let cfg = AccessConfig { approval: true, password_file: Some(pw), ..AccessConfig::default() };
        let a = Approvals::memory();
        a.arrive(&Arrival { code: "KQ7M-4XPA", kind: Kind::App, name: "PC de l'accueil", version: "0.11.11", ip: "192.0.2.9" }, 900).unwrap();
        let g = Gestion::new();
        // Sans session : le formulaire du mot de passe.
        let r = g.handle(&req(false, "/gestion", &[], &[]), &cfg, Some(&a), None);
        assert!(r.html.unwrap().contains("Mot de passe du gestionnaire"));
        // Faux, puis juste.
        let r = g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "non")]), &[]), &cfg, Some(&a), None);
        assert!(r.html.unwrap().contains("Mot de passe incorrect"));
        let r = g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "cheval agrafe")]), &[]), &cfg, Some(&a), None);
        assert_eq!(r.status, 303);
        let value = r.cookies[0].split(';').next().unwrap().split_once('=').unwrap().1.to_string();
        let jar = pairs(&[(COOKIE, &value)]);
        let page = g.handle(&req(false, "/gestion", &[], &jar), &cfg, Some(&a), None).html.unwrap();
        assert!(page.contains("KQ7M-4XPA") && page.contains("PC de l&#39;accueil") && page.contains("Vu il y a 1 min"), "{page}");
        let csrf = g.csrf(&req(false, "/gestion", &[], &jar));
        assert!(page.contains(&csrf));
        // Une décision sans jeton : refusée ; avec : faite.
        let r = g.handle(&req(true, "/gestion", &pairs(&[("code", "KQ7M-4XPA"), ("action", "accepter")]), &jar), &cfg, Some(&a), None);
        assert_eq!(r.status, 403);
        let r = g.handle(&req(true, "/gestion", &pairs(&[("code", "kq7m4xpa"), ("action", "accepter"), ("csrf", &csrf)]), &jar), &cfg, Some(&a), None);
        assert_eq!(r.status, 303);
        assert_eq!(a.status("KQ7M-4XPA").unwrap(), Some(Status::Accepted));
        // D'un autre site : refusé.
        let mut cross = req(true, "/gestion", &[], &jar);
        cross.cross_site = true;
        assert_eq!(g.handle(&cross, &cfg, Some(&a), None).status, 403);
        // Une session échue ne vaut plus.
        let mut late = req(false, "/gestion", &[], &jar);
        late.now = 1000 + SESSION_SECS + 1;
        assert!(g.handle(&late, &cfg, Some(&a), None).html.unwrap().contains("Mot de passe du gestionnaire"));
        // Trop d'essais.
        for _ in 0..ATTEMPTS {
            g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "non")]), &[]), &cfg, Some(&a), None);
        }
        assert_eq!(g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "cheval agrafe")]), &[]), &cfg, Some(&a), None).status, 429);
        std::fs::remove_dir_all(&dir).ok();
    }
}
