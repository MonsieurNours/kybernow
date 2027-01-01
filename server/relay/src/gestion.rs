//! `/gestion` : la page du gestionnaire du relais. L'accueil (la carte des ordinateurs reliés, les
//! demandes en attente), « Appareils » (docs/relais-prive-et-sso.md, 3 : accepter, refuser,
//! retirer), et avec les comptes « Comptes » (suspendre, reprendre, supprimer), « Équipes » et
//! « SSO » (essayer la connexion) ; « Version ». Entrée par le mot de passe du gestionnaire
//! (`[access] password_file`, `config/gestion` par défaut), ou, avec les
//! comptes, par un compte de `[access] managers` connecté dans ce navigateur.
//! Sans script ; formulaires du même site, jeton CSRF signé. Les pages : [`crate::gestion_pages`].

use std::collections::HashMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ring::{digest, hmac};

use crate::accounts::orgs::Kind as OrgKind;
use crate::accounts::pages::{console, esc};
use crate::accounts::{Accounts, store};
use crate::approval::{Approvals, Device, Status};
use crate::accounts::pages::console::Later;
use crate::config::AccessConfig;
use crate::gestion_pages::{self as view, AccountRow, AccountsView, App, Asking, DevicesView, Frame, Health, HomeView, List, Live, Machine, SsoView, Tab, TeamCard, Trial, VersionView};
use crate::hub::Linked;
use crate::pages::{Lang, long_date, t};
use crate::textes::{fill, text};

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

/// Ce que le relais sait de lui-même, pour la carte et « Version ».
#[derive(Debug, Clone, Default)]
pub struct Network {
    pub linked: Vec<Linked>,
    /// Secondes avant l'expiration du certificat.
    pub certificate: Option<i64>,
    /// La commande à taper pour un `docker-compose.yml` plus ancien que le relais.
    pub old_compose: Option<String>,
    /// Le relais tourne depuis (secondes).
    pub uptime: i64,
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

    /// Le gestionnaire de cette requête : « mot de passe » (vide), ou l'adresse d'un compte de `managers`.
    /// Vrai avec elle : sa passkey d'avant est attendue, il n'entre pas encore.
    fn who(&self, req: &Request<'_>, cfg: &AccessConfig, accounts: Option<&Accounts>) -> Option<(String, bool)> {
        let cookie = |name: &str| req.cookies.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
        if let Some(v) = cookie(COOKIE)
            && let Some((exp, sig)) = v.split_once('.')
            && exp.parse::<i64>().is_ok_and(|e| e > req.now)
            && self.check(&format!("gestion:{exp}"), sig)
        {
            return Some((String::new(), false));
        }
        let accounts = accounts?;
        if cfg.managers.is_empty() {
            return None;
        }
        let (email, awaited) = accounts.session_email(cookie(crate::accounts::web::SESSION_COOKIE)?)?;
        cfg.managers.iter().any(|m| m.eq_ignore_ascii_case(&email)).then_some((email, awaited))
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

    /// `approvals` : le relais a les appareils approuvés ; `accounts` : il a les comptes.
    pub fn handle(&self, req: &Request<'_>, cfg: &AccessConfig, approvals: Option<&Approvals>, accounts: Option<&Accounts>, net: &Network) -> Reply {
        let lang = req.lang;
        let q = format!("?lang={}", lang.code());
        let redirect = |to: &str, cookies: Vec<String>| Reply { status: 303, location: Some(format!("{to}{q}")), cookies, ..Reply::default() };
        let html = |status: u16, html: String| Reply { status, html: Some(html), ..Reply::default() };
        let login = |status: u16, error: Option<String>| html(status, view::login(lang, accounts.is_some(), error.as_deref()));
        if req.post && req.cross_site {
            return html(403, view::refused(lang));
        }
        let path = match req.path.trim_end_matches('/') {
            // Un relais sans demande d'accord gardait ses comptes ici.
            "" => "/gestion",
            path => path,
        };
        match (path, req.post) {
            ("/gestion/connexion", true) => {
                if self.limited(req.ip) {
                    return login(429, Some(t(lang, "Trop d’essais. Réessayez dans un quart d’heure.", "Too many attempts. Try again in a quarter of an hour.")));
                }
                let typed = req.form.iter().find(|(k, _)| k == "password").map(|(_, v)| v.as_str()).unwrap_or("");
                if !self.password_ok(cfg, typed) {
                    self.failed(req.ip);
                    tracing::warn!("gestion : mot de passe refusé");
                    tracing::debug!(ip = %req.ip, "gestion : mot de passe refusé");
                    return login(200, Some(esc(text(lang, "relay.pages.manager.thatIsntTheRightPassword"))));
                }
                let exp = req.now + SESSION_SECS;
                let value = format!("{exp}.{}", self.sign(&format!("gestion:{exp}")));
                tracing::info!("gestion : connexion par mot de passe");
                tracing::debug!(ip = %req.ip, "gestion : connexion par mot de passe");
                return redirect("/gestion", vec![format!("{COOKIE}={value}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age={SESSION_SECS}")]);
            }
            ("/gestion/connexion", false) => return redirect("/gestion", Vec::new()),
            ("/gestion/deconnexion", true) => return redirect("/gestion", vec![format!("{COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0")]),
            _ => {}
        }
        // Tout le reste demande une entrée.
        let who = match self.who(req, cfg, accounts) {
            Some((who, false)) => who,
            Some((_, true)) => {
                let why = t(
                    lang,
                    "Votre mot de passe a été refait par e-mail : pour gérer ce relais avec votre compte, connectez-vous d’abord avec la passkey que vous aviez déjà, ou entrez le mot de passe du gestionnaire.",
                    "Your password was reset by email: to manage this relay with your account, first sign in with the passkey you already had, or enter the manager password.",
                );
                return login(403, Some(why));
            }
            None => return login(200, None),
        };
        // Pour le journal : le numéro du compte, pas son adresse.
        let by = match accounts.filter(|_| !who.is_empty()) {
            Some(a) => a.db().account_by_email(&who).ok().flatten().map_or("un compte".into(), |a| format!("compte {}", a.id)),
            None => "mot de passe".to_string(),
        };
        let field = |k: &str| req.form.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
        let query = |k: &str| req.query.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
        if req.post && !self.csrf_ok(req, field("csrf")) {
            return html(403, view::refused(lang));
        }
        let csrf = self.csrf(req);
        let devices = approvals.map(Approvals::list).transpose().unwrap_or_else(|e| {
            tracing::warn!("gestion : {e:#}");
            None
        });
        let devices = devices.unwrap_or_default();
        let pending = devices.iter().filter(|d| d.status == Status::Pending).count();
        let frame = |here: Tab| Frame { lang, csrf: &csrf, here, pending, accounts: accounts.is_some(), by_account: !who.is_empty() };
        let ctx = Ctx { lang, now: req.now, net, devices: &devices, accounts, who: &who, approval: approvals.is_some() };
        match (path, req.post) {
            ("/gestion", true) => {
                let back = if field("vers") == Tab::Devices.path() { Tab::Devices.path() } else { "/gestion" };
                let (Some(approvals), Some(code)) = (approvals, kybernow_tunnel::device::normalize_code(field("code"))) else { return redirect(back, Vec::new()) };
                let done = match field("action") {
                    "accepter" => approvals.decide(&code, Status::Accepted, req.now),
                    "refuser" => approvals.decide(&code, Status::Denied, req.now),
                    "retirer" => approvals.remove(&code),
                    _ => Ok(false),
                };
                match done {
                    Ok(_) => tracing::info!(appareil = %code, action = field("action"), par = %by, "gestion"),
                    Err(e) => tracing::warn!("gestion : {e:#}"),
                }
                redirect(back, Vec::new())
            }
            ("/gestion", false) => html(200, view::home(&frame(Tab::Home), &ctx.home(query("fiche")))),
            ("/gestion/appareils", false) => {
                let list = match query("liste") {
                    "apps" if approvals.is_some() => List::Apps,
                    "refuses" if approvals.is_some() => List::Refused,
                    _ => List::Computers,
                };
                let search: String = query("nom").trim().chars().take(64).collect();
                let v = DevicesView {
                    asking: ctx.asking(),
                    approval: approvals.is_some(),
                    machines: ctx.machines(),
                    apps: ctx.apps(Status::Accepted),
                    refused: ctx.apps(Status::Denied),
                    list,
                    search,
                    removing: query("retirer").to_string(),
                };
                html(200, view::devices(&frame(Tab::Devices), &v))
            }
            ("/gestion/version", false) => html(200, view::version(&frame(Tab::Version), &ctx.version())),
            ("/gestion/comptes", post) if accounts.is_some() => {
                let accounts = accounts.expect("vérifié");
                if post {
                    let (notice, account) = decide_account(accounts, field("action"), field("email"), &who);
                    if !matches!(notice, "soi" | "erreur" | "sans-codes" | "sans-attente") {
                        // Le numéro du compte, pas son adresse : un compte supprimé ne reste pas dans le journal.
                        tracing::info!(action = field("action"), compte = account, par = %by, "gestion des comptes");
                    }
                    return Reply { status: 303, location: Some(format!("/gestion/comptes{q}&avis={notice}")), ..Reply::default() };
                }
                let notice = account_notice(lang, query("avis"));
                match ctx.accounts(query("supprimer"), query("codes"), query("verifier")) {
                    Ok(v) => html(200, view::accounts(&frame(Tab::Accounts), &AccountsView { notice, ..v })),
                    Err(e) => {
                        tracing::warn!("gestion : {e:#}");
                        let why = t(lang, "La base des comptes ne répond pas.", "The accounts database isn’t answering.");
                        html(500, view::accounts(&frame(Tab::Accounts), &AccountsView { notice: Some((why, false)), ..AccountsView::default() }))
                    }
                }
            }
            ("/gestion/equipes", false) if accounts.is_some() => html(200, view::teams(&frame(Tab::Teams), &ctx.teams())),
            ("/gestion/sso", false) if accounts.is_some() => html(200, view::sso(&frame(Tab::Sso), &ctx.sso())),
            // Une vraie connexion chez le fournisseur ; au retour, aucune session n'est ouverte.
            ("/gestion/sso/essai", false) if accounts.is_some_and(|a| !a.sso.providers.is_empty()) => {
                let accounts = accounts.expect("vérifié");
                let n = query("p").parse::<usize>().unwrap_or(0);
                if n >= accounts.sso.providers.len() {
                    return redirect("/gestion/sso", Vec::new());
                }
                match crate::accounts::web::sso_trial(accounts, n, req.now) {
                    Ok((url, cookie)) => Reply { status: 303, location: Some(url), cookies: vec![cookie], ..Reply::default() },
                    Err(e) => {
                        tracing::warn!("essai du SSO : {e:#}");
                        *accounts.sso_tested.lock().unwrap_or_else(|e| e.into_inner()) = Some((req.now, false, n));
                        redirect("/gestion/sso", Vec::new())
                    }
                }
            }
            _ => html(404, crate::pages::not_found(lang)),
        }
    }
}

/// Suspendre, reprendre ou supprimer un compte, ou retirer son application de codes ; ce qu'il s'est passé,
/// et le numéro du compte.
pub(crate) fn decide_account(accounts: &Accounts, action: &str, email: &str, who: &str) -> (&'static str, Option<i64>) {
    // Le compte, pas l'adresse telle qu'elle est écrite : espaces et majuscules ne le changent pas.
    let id = |email: &str| crate::accounts::normalize_email(email).and_then(|e| accounts.db().account_by_email(&e).ok().flatten()).map(|a| a.id);
    let Some(account) = id(email) else { return ("erreur", None) };
    // Un gestionnaire ne se ferme pas la porte : rien à changer ici au compte par lequel il est entré.
    // Le mot de passe du gestionnaire n'est celui d'aucun compte : il les change tous.
    if !who.is_empty() && id(who) == Some(account) {
        return ("soi", Some(account));
    }
    let done = match action {
        "suspendre" => accounts.suspend(email, true).map(|_| "suspendu"),
        "reprendre" => accounts.suspend(email, false).map(|_| "repris"),
        "supprimer" => accounts.erase_by_email(email).map(|_| "supprime"),
        "verifier" => accounts.accept_person(email).map(|done| if done { "verifie" } else { "sans-attente" }),
        "retirer-codes" => accounts.remove_codes(email).map(|done| if done { "codes" } else { "sans-codes" }),
        _ => Ok(""),
    };
    let notice = done.unwrap_or_else(|e| {
        tracing::warn!("gestion des comptes : {e:#}");
        "erreur"
    });
    (notice, Some(account))
}

fn account_notice(lang: Lang, notice: &str) -> Option<(String, bool)> {
    let (words, ok) = match notice {
        "suspendu" => (t(lang, "Compte suspendu : ses sessions sont fermées.", "Account suspended: its sessions are closed."), true),
        "repris" => (t(lang, "Compte réactivé : il peut se reconnecter.", "Account turned back on: it can sign in again."), true),
        "supprime" => (t(lang, "Compte supprimé.", "Account deleted."), true),
        "codes" => (t(lang, "Application de codes retirée : la connexion n’en demande plus.", "Code app removed: signing in no longer asks for a code."), true),
        "verifie" => (t(lang, "C’est noté : cette personne gère de nouveau ses équipes.", "Noted: this person manages their teams again."), true),
        "sans-attente" => (t(lang, "Ce compte n’attendait rien.", "This account wasn’t waiting for anything."), false),
        "sans-codes" => (t(lang, "Ce compte n’a pas d’application de codes.", "This account has no code app."), false),
        "soi" => (t(lang, "Vous ne pouvez pas changer votre propre compte ici.", "You can’t change your own account here."), false),
        "erreur" => (t(lang, "Ce compte n’a pas changé : réessayez.", "This account didn’t change: try again."), false),
        _ => return None,
    };
    Some((words, ok))
}

/// De quoi remplir les pages.
struct Ctx<'a> {
    lang: Lang,
    now: i64,
    net: &'a Network,
    devices: &'a [Device],
    accounts: Option<&'a Accounts>,
    /// Le compte de la personne qui gère ; vide : entrée par le mot de passe.
    who: &'a str,
    approval: bool,
}

/// Ce que cette version change, dans ses mots.
const NOTES: [(&str, &str); 3] = [
    ("Toutes les pages du relais ont changé d’allure, en clair et en sombre.", "Every page of the relay has a new look, in light and dark."),
    ("Les demandes d’accès s’affichent dès l’accueil de la gestion.", "Access requests show up right on the management home page."),
    ("La connexion d’entreprise s’essaie d’ici, sans ouvrir de session.", "The company sign-in can be tested from here, without opening a session."),
];

impl Ctx<'_> {
    fn tr(&self, fr: &str, en: &str) -> String {
        t(self.lang, fr, en)
    }

    /// « À l'instant », « Il y a 4 min », « Hier », « Le 3 décembre ».
    fn ago(&self, at: i64) -> String {
        let ago = (self.now - at).max(0);
        match (self.lang, ago) {
            (_, a) if a < 60 => self.tr("À l’instant", "Just now"),
            (Lang::Fr, a) if a < 3600 => format!("Il y a {} min", a / 60),
            (Lang::En, a) if a < 3600 => format!("{} min ago", a / 60),
            (Lang::Fr, a) if a < 12 * 3600 => format!("Il y a {} h", a / 3600),
            (Lang::En, a) if a < 12 * 3600 => format!("{} h ago", a / 3600),
            _ => console::upper_first(&console::past_day(self.lang, at, self.now)),
        }
    }

    /// « Vu hier », après « Hors ligne ».
    fn seen(&self, at: i64) -> String {
        let ago = console::lower_first(&self.ago(at));
        self.tr(&format!("Vu {ago}"), &format!("Seen {ago}"))
    }

    fn asking(&self) -> Vec<Asking> {
        self.devices
            .iter()
            .filter(|d| d.status == Status::Pending)
            .map(|d| {
                let kind = if d.kind == "station" { "KyberNow Station" } else { "KyberNow Link" };
                let name = match (d.name.is_empty(), d.kind == "station") {
                    (false, _) => d.name.clone(),
                    (true, true) => self.tr("Un ordinateur", "A computer"),
                    (true, false) => self.tr("Une app", "An app"),
                };
                // L'adresse aide à reconnaître un appareil qui ne donne pas son nom.
                Asking { code: d.code.clone(), name, detail: format!("{kind} · {} · {}", self.ago(d.last_seen), d.ip) }
            })
            .collect()
    }

    fn apps(&self, status: Status) -> Vec<App> {
        self.devices
            .iter()
            .filter(|d| d.status == status && (d.kind != "station" || status == Status::Denied))
            .map(|d| {
                let app = if d.kind == "station" { "KyberNow Station" } else { "KyberNow Link" };
                App {
                    code: d.code.clone(),
                    name: if d.name.is_empty() { d.code.clone() } else { d.name.clone() },
                    app: format!("{app} {}", d.version).trim().to_string(),
                    on: false,
                    seen: self.seen(d.last_seen),
                }
            })
            .collect()
    }

    /// Les ordinateurs du relais : ceux qui sont reliés, ceux des équipes, ceux qu'il a acceptés. Un
    /// ordinateur personnel n'a pas de nom ici : il n'est montré que par le code de l'appareil.
    fn machines(&self) -> Vec<Machine> {
        let (rows, teams) = match self.accounts {
            Some(a) => {
                let db = a.db();
                (db.all_stations().unwrap_or_default(), db.all_teams().unwrap_or_default())
            }
            None => Default::default(),
        };
        let me = self.accounts.filter(|_| !self.who.is_empty()).and_then(|a| a.db().account_by_email(self.who).ok().flatten());
        let accepted = |code: &str| self.devices.iter().find(|d| !code.is_empty() && d.code == code && d.status == Status::Accepted);
        let mut list = Vec::new();
        let mut known = Vec::new();
        for l in &self.net.linked {
            let row = rows.iter().find(|r| r.id == l.id);
            let team = row.and_then(|r| r.org).and_then(|o| teams.iter().find(|t| t.id == o));
            let admin = match (&me, row, self.accounts) {
                (Some(me), Some(r), Some(a)) => a.standing(me, r).is_some_and(|s| s.rights.has(kybernow_tunnel::access::Right::Admin)),
                _ => false,
            };
            // La même chose que dans son espace : rien de plus parce qu'il gère le relais.
            let web = match (&me, row, self.accounts) {
                (Some(me), Some(r), Some(a)) => a.screen_view(me, r).and_then(|s| Later::of(self.lang, &s, a.now()).web),
                _ => None,
            };
            let (name, group) = match (team, row) {
                (Some(team), Some(r)) => (r.name.clone(), team.name.clone()),
                // Le sien, ou celui dont on lui a donné la charge : il en voit déjà le nom dans son espace.
                (None, Some(r)) if admin || web.is_some() => (r.name.clone(), self.tr("Aucune", "None")),
                (_, Some(_)) => (self.numbered(self.tr("Ordinateur personnel", "Personal computer"), &l.code), self.tr("Aucune", "None")),
                _ => (self.numbered(self.tr("Ordinateur", "Computer"), &l.code), self.tr("Aucune", "None")),
            };
            let words = if l.session { self.tr("Une session passe par ce relais", "A session goes through this relay") } else { text(self.lang, "admin.features.etat.libre").to_string() };
            list.push(Machine {
                id: l.id.clone(),
                name,
                team: group,
                live: if l.session { Live::Session } else { Live::Linked },
                words,
                code: accepted(&l.code).map(|d| d.code.clone()).unwrap_or_default(),
                admin,
                web,
                ..Machine::default()
            });
            known.push(l.code.clone());
        }
        let off = text(self.lang, "admin.features.etat.eteint").to_string();
        for r in rows.iter().filter(|r| !self.net.linked.iter().any(|l| l.id == r.id)) {
            if let Some(team) = r.org.and_then(|o| teams.iter().find(|t| t.id == o)) {
                list.push(Machine { id: r.id.clone(), name: r.name.clone(), team: team.name.clone(), words: off.clone(), ..Machine::default() });
            }
        }
        for d in self.devices.iter().filter(|d| d.kind == "station" && d.status == Status::Accepted && !known.contains(&d.code)) {
            list.push(Machine {
                id: d.code.clone(),
                name: self.numbered(self.tr("Ordinateur", "Computer"), &d.code),
                team: self.tr("Aucune", "None"),
                words: format!("{off} · {}", self.seen(d.last_seen)),
                code: d.code.clone(),
                ..Machine::default()
            });
        }
        list
    }

    fn numbered(&self, name: String, code: &str) -> String {
        if code.is_empty() { name } else { format!("{name} {code}") }
    }

    fn home(&self, open: &str) -> HomeView {
        let machines = self.machines();
        let mut foot = Vec::new();
        let mut health = Health::Good;
        if let Some(a) = self.accounts {
            let db = a.db();
            match db.all_accounts() {
                Ok(list) => {
                    let names: Vec<String> = list.iter().map(|(a, _)| store::shown_name(&a.name, &a.email)).collect();
                    foot.push((Tab::Accounts, self.first(names)));
                }
                Err(e) => {
                    tracing::warn!("gestion : {e:#}");
                    health = Health::Problem(esc(text(self.lang, "relay.admin.status.problem.text")));
                }
            }
            foot.push((Tab::Teams, self.first(db.all_teams().unwrap_or_default().into_iter().map(|t| t.name).collect())));
            let sso = a.sso.names();
            foot.push((Tab::Sso, if sso.is_empty() { text(self.lang, "relay.admin.sso.off").to_string() } else { fill(text(self.lang, "relay.admin.sso.on"), &[("equipe", &sso.join(", "))]) }));
        }
        foot.push((Tab::Version, fill(text(self.lang, "relay.admin.version.current"), &[("version", crate::hub::VERSION)])));
        if matches!(health, Health::Good) {
            if self.net.old_compose.is_some() {
                health = Health::Watch(esc(text(self.lang, "relay.admin.status.watch.text")));
            } else if let Some(left) = self.net.certificate.filter(|s| *s < 10 * 86_400) {
                let days = (left / 86_400).max(0);
                health = Health::Watch(self.tr(
                    &format!("Le certificat du relais ne vaut plus que {days} jours. Il aurait dû se renouveler seul."),
                    &format!("The relay’s certificate is only valid for {days} more days. It should have renewed by itself."),
                ));
            }
        }
        HomeView { health, asking: self.asking(), sessions: machines.iter().filter(|m| m.live == Live::Session).count(), machines, open: open.to_string(), foot, later_size: None }
    }

    /// Les trois premiers noms, et combien il y en a de plus.
    fn first(&self, names: Vec<String>) -> String {
        if names.is_empty() {
            return self.tr("Aucun pour l’instant", "None yet");
        }
        let more = names.len().saturating_sub(3);
        let shown = names.into_iter().take(3).collect::<Vec<_>>().join(", ");
        if more > 0 { format!("{shown} {}", fill(text(self.lang, "relay.admin.plus"), &[("n", &more.to_string())])) } else { shown }
    }

    fn accounts(&self, deleting: &str, uncoding: &str, checking: &str) -> anyhow::Result<AccountsView> {
        let accounts = self.accounts.expect("vérifié");
        let db = accounts.db();
        let list = db.all_accounts()?;
        let rows = list
            .into_iter()
            .map(|(a, sso)| {
                let teams: Vec<String> = db.orgs_of(a.id).unwrap_or_default().into_iter().filter(|(o, _)| o.kind == OrgKind::Team).map(|(o, _)| o.name).collect();
                AccountRow {
                    how: match (sso, a.password.starts_with('!')) {
                        (true, _) => self.tr("Entreprise (SSO)", "Company (SSO)"),
                        (false, true) => self.tr("Passkey", "Passkey"),
                        _ => self.tr("Mot de passe", "Password"),
                    },
                    teams: if teams.is_empty() { self.tr("Aucune", "None") } else { teams.join(", ") },
                    seen: a.signed_in_at.map(|at| self.ago(at)).unwrap_or_else(|| self.tr("Jamais connecté", "Never signed in")),
                    suspended: a.suspended(),
                    codes: db.has_codes(a.id).unwrap_or(false),
                    awaited: db.passkey_awaited(a.id).unwrap_or(false),
                    mine: !self.who.is_empty() && a.email.eq_ignore_ascii_case(self.who),
                    email: a.email,
                    name: a.name,
                }
            })
            .collect();
        let fates = db.account_by_email(deleting).ok().flatten().filter(|_| !deleting.is_empty()).map(|a| self.fates(&crate::accounts::web::org_fates(&db, a.id))).unwrap_or_default();
        Ok(AccountsView { rows, deleting: deleting.to_string(), uncoding: uncoding.to_string(), checking: checking.to_string(), fates, notice: None })
    }

    /// Ce que deviennent ses familles et équipes. Une famille n'est jamais nommée ici, ni ceux qui en
    /// font partie, ni ses ordinateurs.
    fn fates(&self, list: &[(crate::accounts::orgs::Org, crate::accounts::pages::OrgFate)]) -> Vec<String> {
        use crate::accounts::pages::OrgFate;
        let computers = |n: usize| match n {
            1 => self.tr("son ordinateur", "its computer"),
            n => self.tr(&format!("ses {n} ordinateurs"), &format!("its {n} computers")),
        };
        list.iter()
            .filter_map(|(org, fate)| {
                let name = &org.name;
                Some(match (org.kind == OrgKind::Family, fate) {
                    (true, OrgFate::Kept(_)) => return None,
                    (true, OrgFate::Passed(_)) => self.tr("Une famille passe à un autre de ses membres.", "A family goes to another of its members."),
                    (true, OrgFate::Erased(l)) if l.is_empty() => self.tr("Une famille est effacée aussi : cette personne en est le seul membre.", "A family is erased too: this person is its only member."),
                    (true, OrgFate::Erased(l)) => self.tr(
                        &format!("Une famille est effacée aussi, avec {} : cette personne en est le seul membre.", computers(l.len())),
                        &format!("A family is erased too, along with {}: this person is its only member.", computers(l.len())),
                    ),
                    (false, OrgFate::Kept(other)) => self.tr(&format!("{name} garde ses ordinateurs : {other} en est aussi propriétaire."), &format!("{name} keeps its computers: {other} is also an owner.")),
                    (false, OrgFate::Passed(heir)) => self.tr(&format!("{name} garde ses ordinateurs : {heir} en devient propriétaire."), &format!("{name} keeps its computers: {heir} becomes its owner.")),
                    (false, OrgFate::Erased(l)) if l.is_empty() => self.tr(&format!("{name} est effacée aussi : cette personne en est le seul membre."), &format!("{name} is erased too: this person is its only member.")),
                    (false, OrgFate::Erased(l)) => self.tr(
                        &format!("{name} est effacée aussi, avec {} ({}) : cette personne en est le seul membre.", computers(l.len()), l.join(", ")),
                        &format!("{name} is erased too, along with {} ({}): this person is its only member.", computers(l.len()), l.join(", ")),
                    ),
                })
            })
            .collect()
    }

    fn teams(&self) -> Vec<TeamCard> {
        let machines = self.machines();
        let db = self.accounts.expect("vérifié").db();
        db.all_teams()
            .unwrap_or_default()
            .into_iter()
            .map(|org| {
                let stations = db.stations_of_org(org.id).unwrap_or_default();
                TeamCard {
                    people: db.members(org.id).unwrap_or_default().into_iter().map(|m| store::shown_name(&m.name, &m.email)).collect(),
                    machines: stations.iter().filter_map(|s| machines.iter().find(|m| m.id == s.id).cloned()).collect(),
                    name: org.name,
                }
            })
            .collect()
    }

    fn sso(&self) -> SsoView {
        let accounts = self.accounts.expect("vérifié");
        let tested = *accounts.sso_tested.lock().unwrap_or_else(|e| e.into_inner());
        // Avec plusieurs fournisseurs, dire lequel a été essayé.
        let which = tested.and_then(|(_, _, n)| accounts.sso.providers.get(n)).filter(|_| accounts.sso.providers.len() > 1).map(|p| format!("{} · ", p.cfg.name)).unwrap_or_default();
        let only: Vec<String> = accounts.sso.providers.iter().filter(|p| p.cfg.only).flat_map(|p| p.cfg.domains.clone()).collect();
        SsoView {
            providers: accounts.sso.names(),
            callback: crate::accounts::web::sso_callback(&accounts.public_url),
            password: if only.is_empty() {
                self.tr("Permise pour tous les comptes", "Allowed for every account")
            } else {
                let list = only.join(", ");
                self.tr(&format!("Permise, sauf pour {list}"), &format!("Allowed, except for {list}"))
            },
            trial: match tested {
                // Un essai récent se montre en haut ; ensuite, il redevient une ligne.
                Some((at, true, _)) if self.now - at < 120 => Trial::Passed,
                Some((_, false, _)) => Trial::Failed,
                _ => Trial::None,
            },
            last: which.clone() + &match tested {
                Some((at, true, _)) if self.now - at < 60 => self.ago(at),
                Some((at, true, _)) => fill(text(self.lang, "relay.admin.sso.dernierV"), &[("quand", &self.ago(at))]),
                Some((at, false, _)) => self.tr(&format!("{}, sans résultat", self.ago(at)), &format!("{}, with no result", self.ago(at))),
                None => self.tr("Aucun depuis que le relais tourne", "None since the relay started"),
            },
        }
    }

    fn version(&self) -> VersionView {
        let ok = self.tr("À jour", "Up to date");
        let mut running = vec![(self.tr("Relais", "Relay"), "", crate::hub::VERSION.to_string())];
        running.push(match &self.net.old_compose {
            Some(_) => (self.tr("Fichier docker-compose", "docker-compose file"), "alerte", self.tr("Plus ancien que le relais", "Older than the relay")),
            None => (self.tr("Fichier docker-compose", "docker-compose file"), "", ok),
        });
        if let Some(left) = self.net.certificate {
            let until = long_date(self.lang, self.now + left);
            running.push((self.tr("Certificat", "Certificate"), if left < 10 * 86_400 { "alerte" } else { "" }, self.tr(&format!("Valable jusqu’au {until}"), &format!("Valid until {until}"))));
        }
        if let Some(a) = self.accounts {
            let start = Instant::now();
            let answered = a.db().version().is_ok();
            let ms = start.elapsed().as_millis().max(1);
            running.push(match answered {
                true => (self.tr("Base des comptes", "Accounts database"), "", self.tr(&format!("Répond en {ms} ms"), &format!("Answers in {ms} ms"))),
                false => (self.tr("Base des comptes", "Accounts database"), "alerte", self.tr("Ne répond pas", "Not answering")),
            });
        }
        let _ = self.approval;
        let since = console::past_day(self.lang, self.now - self.net.uptime, self.now);
        VersionView {
            version: crate::hub::VERSION.to_string(),
            state: self.tr(&format!("Il tourne depuis {}", since.trim_start_matches("on ")), &format!("Running since {}", since.trim_start_matches("on "))),
            notes: NOTES.iter().map(|(fr, en)| self.tr(fr, en)).collect(),
            running,
            command: self.net.old_compose.clone(),
        }
    }
}

impl Default for Gestion {
    fn default() -> Self {
        Gestion::new()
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
        a.arrive(&Arrival { code: "KQ7M-4XPA", kind: Kind::App, name: "PC de l’accueil", version: "0.11.11", ip: "192.0.2.9" }, 900).unwrap();
        let g = Gestion::new();
        // Sans session : le formulaire du mot de passe.
        let r = g.handle(&req(false, "/gestion", &[], &[]), &cfg, Some(&a), None, &Network::default());
        assert!(r.html.unwrap().contains("Mot de passe du gestionnaire"));
        // Faux, puis juste.
        let r = g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "non")]), &[]), &cfg, Some(&a), None, &Network::default());
        assert!(r.html.unwrap().contains("Ce n’est pas le bon mot de passe."));
        let r = g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "cheval agrafe")]), &[]), &cfg, Some(&a), None, &Network::default());
        assert_eq!(r.status, 303);
        let value = r.cookies[0].split(';').next().unwrap().split_once('=').unwrap().1.to_string();
        let jar = pairs(&[(COOKIE, &value)]);
        let page = g.handle(&req(false, "/gestion", &[], &jar), &cfg, Some(&a), None, &Network::default()).html.unwrap();
        assert!(page.contains("KQ7M-4XPA") && page.contains("PC de l’accueil") && page.contains("KyberNow Link · Il y a 1 min"), "{page}");
        let csrf = g.csrf(&req(false, "/gestion", &[], &jar));
        assert!(page.contains(&csrf));
        // Une décision sans jeton : refusée ; avec : faite.
        let r = g.handle(&req(true, "/gestion", &pairs(&[("code", "KQ7M-4XPA"), ("action", "accepter")]), &jar), &cfg, Some(&a), None, &Network::default());
        assert_eq!(r.status, 403);
        let r = g.handle(&req(true, "/gestion", &pairs(&[("code", "kq7m4xpa"), ("action", "accepter"), ("csrf", &csrf)]), &jar), &cfg, Some(&a), None, &Network::default());
        assert_eq!(r.status, 303);
        assert_eq!(a.status("KQ7M-4XPA").unwrap(), Some(Status::Accepted));
        // D'un autre site : refusé.
        let mut cross = req(true, "/gestion", &[], &jar);
        cross.cross_site = true;
        assert_eq!(g.handle(&cross, &cfg, Some(&a), None, &Network::default()).status, 403);
        // Une session échue ne vaut plus.
        let mut late = req(false, "/gestion", &[], &jar);
        late.now = 1000 + SESSION_SECS + 1;
        assert!(g.handle(&late, &cfg, Some(&a), None, &Network::default()).html.unwrap().contains("Mot de passe du gestionnaire"));
        // Trop d'essais.
        for _ in 0..ATTEMPTS {
            g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "non")]), &[]), &cfg, Some(&a), None, &Network::default());
        }
        assert_eq!(g.handle(&req(true, "/gestion/connexion", &pairs(&[("password", "cheval agrafe")]), &[]), &cfg, Some(&a), None, &Network::default()).status, 429);
        std::fs::remove_dir_all(&dir).ok();
    }
}
