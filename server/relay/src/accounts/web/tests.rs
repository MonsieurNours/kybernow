//! Les parcours des comptes, sans réseau : un ou plusieurs navigateurs (leurs
//! cookies), une base en mémoire, une boîte d'e-mails en mémoire, une horloge
//! réglable.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use super::*;
use crate::accounts::mail::Outbox;
use crate::accounts::password::Hasher;
use crate::accounts::store::Store;
use crate::accounts::{Clock, Keys};

const T0: i64 = 1_795_392_000;
const PASSWORD: &str = "cheval agrafe pile";

struct World {
    acc: Arc<Accounts>,
    outbox: Arc<Outbox>,
    clock: Arc<AtomicI64>,
}

fn world(smtp: bool) -> World {
    world_approval(smtp, true)
}
/// `approval` : « appareils approuvés » du relais (`[access] approval`).
fn world_approval(smtp: bool, approval: bool) -> World {
    let clock = Arc::new(AtomicI64::new(T0));
    let c = clock.clone();
    let clock_fn: Clock = Arc::new(move || c.load(Ordering::Relaxed));
    let outbox = Arc::new(Outbox::default());
    let mailer: Option<Arc<dyn crate::accounts::mail::Mailer>> = if smtp { Some(outbox.clone()) } else { None };
    let mut acc = Accounts::with(Store::memory(T0).unwrap(), Keys::new(&[9u8; 32]), mailer, "https://share.test".into(), Hasher::fast(), clock_fn);
    acc.approval_required = approval;
    World { acc: Arc::new(acc), outbox, clock }
}

impl World {
    fn browser(&self) -> Browser {
        self.browser_at("192.0.2.10")
    }

    fn browser_at(&self, ip: &str) -> Browser {
        Browser { acc: self.acc.clone(), jar: HashMap::new(), ip: ip.parse().unwrap(), cross_site: false }
    }

    fn advance(&self, secs: i64) {
        self.clock.fetch_add(secs, Ordering::Relaxed);
    }

    fn now(&self) -> i64 {
        self.clock.load(Ordering::Relaxed)
    }

    /// Le dernier e-mail vers cette adresse.
    fn mail(&self, to: &str) -> mail::Mail {
        self.outbox.last_to(to).unwrap_or_else(|| panic!("pas d’e-mail pour {to}"))
    }

    /// Accepte toutes les invitations qui attendent ce compte (REL-11 : plus d'ajout direct).
    fn accept_invites(&self, email: &str) -> usize {
        let db = self.acc.db();
        let account = db.account_by_email(email).unwrap().unwrap();
        let list = db.pending_invites(email, self.now()).unwrap();
        for i in &list {
            assert!(db.accept_invite(account.id, email, i.kind, i.id, self.now()).unwrap());
        }
        list.len()
    }

    /// Le code TOTP courant d'un compte.
    fn totp_code(&self, email: &str, offset_steps: i64) -> String {
        let db = self.acc.db();
        let account = db.account_by_email(email).unwrap().unwrap();
        let sealed = db.totp(account.id).unwrap().unwrap().secret;
        let secret = self.acc.keys.open(account.id, &sealed).unwrap();
        totp::code(&secret, totp::step_at(self.now()) + offset_steps)
    }
}

/// Un navigateur : ses cookies.
struct Browser {
    acc: Arc<Accounts>,
    jar: HashMap<String, String>,
    ip: IpAddr,
    cross_site: bool,
}

fn after<'a>(text: &'a str, marker: &str) -> &'a str {
    let i = text.find(marker).unwrap_or_else(|| panic!("« {marker} » absent"));
    &text[i + marker.len()..]
}

/// Ce qui suit `marker`, jusqu'à `end`.
fn between<'a>(text: &'a str, marker: &str, end: &str) -> &'a str {
    let rest = after(text, marker);
    &rest[..rest.find(end).unwrap()]
}

impl Browser {
    fn request(&mut self, method: Method, target: &str, form: &[(&str, &str)]) -> Reply {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut form: Vec<(String, String)> = form.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        if method == Method::Post && !form.iter().any(|(k, _)| k == "csrf") {
            if !self.jar.contains_key(CSRF_COOKIE) {
                self.request(Method::Get, "/compte/connexion", &[]);
            }
            let csrf = self.acc.keys.sign(format!("csrf:{}", self.jar[CSRF_COOKIE]).as_bytes());
            form.push(("csrf".into(), csrf));
        }
        let query = parse_pairs(query);
        let lang = Lang::of_request(Some(&query.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&")), Some("fr-FR"));
        let req = Request {
            method,
            path: path.into(),
            query,
            cookies: self.jar.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            form,
            ip: self.ip,
            lang,
            user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0".into(),
            cross_site: self.cross_site,
        };
        let reply = self.acc.handle(&req);
        for c in &reply.cookies {
            let (pair, attrs) = c.split_once(';').unwrap();
            let (name, value) = pair.split_once('=').unwrap();
            if attrs.contains("Max-Age=0") {
                self.jar.remove(name);
            } else {
                self.jar.insert(name.into(), value.into());
            }
        }
        reply
    }

    fn get(&mut self, target: &str) -> Reply {
        self.request(Method::Get, target, &[])
    }

    fn post(&mut self, target: &str, form: &[(&str, &str)]) -> Reply {
        self.request(Method::Post, target, form)
    }

    fn sign_in(&mut self, email: &str, password: &str) -> Reply {
        self.post("/compte/connexion?lang=fr", &[("email", email), ("password", password)])
    }
}

fn html(r: &Reply) -> &str {
    r.html.as_deref().unwrap_or_else(|| panic!("pas de page ({} → {:?})", r.status, r.location))
}

fn location(r: &Reply) -> &str {
    assert_eq!(r.status, 303, "redirection attendue : {:?}", r.html.as_deref().map(|h| &h[h.len().saturating_sub(600)..]));
    r.location.as_deref().unwrap()
}

#[test]
fn inscription_verification_connexion_et_double_authentification() {
    let w = world(true);
    let mut b = w.browser();
    let page = b.get("/compte/inscription?lang=fr");
    assert_eq!(page.status, 200);
    assert!(html(&page).contains("Créer votre compte"));
    // Tout ce qui ne va pas est dit d'un coup, sous chaque champ ; le mot de passe n'est jamais renvoyé.
    let r = b.post("/compte/inscription?lang=fr", &[("name", ""), ("email", "ana@"), ("password", "azertyu")]);
    for text in ["Entrez votre nom.", "Il manque la fin de l’adresse", "Encore 3 caractères.", "Cochez cette case"] {
        assert!(html(&r).contains(text), "{text}");
    }
    assert!(html(&r).contains(r#"value="ana@""#) && !html(&r).contains("azertyu"));
    // Mot de passe trop connu : refusé, les champs restent.
    let r = b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "Ana@Exemple.org"), ("password", "motdepasse123"), ("conditions", "1")]);
    assert!(html(&r).contains("trop courant") && html(&r).contains(r#"value="Ana@Exemple.org""#));
    assert_eq!(w.outbox.0.lock().unwrap().len(), 0);
    let r = b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "Ana@Exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    assert_eq!(location(&r), "/compte/verifier?lang=fr");
    assert!(b.jar.contains_key(PENDING_COOKIE) && !b.jar.contains_key(SESSION_COOKIE));
    // L'e-mail : le code et le lien (24 h), en français.
    let mail = w.mail("ana@exemple.org");
    assert!(mail.subject.starts_with("Votre code KyberNow"));
    assert!(mail.text.contains("https://share.test/compte/verifier?jeton="));
    let code: String = between(&mail.text, "    ", "\n").chars().filter(char::is_ascii_digit).collect();
    assert_eq!(code.len(), 6);
    let page = b.get("/compte/verifier?lang=fr");
    assert!(html(&page).contains("<b>ana@exemple.org</b>"));
    // Adresse pas encore vérifiée : la connexion renvoie vers la vérification (et un nouvel e-mail).
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/verifier?lang=fr");
    let code: String = between(&w.mail("ana@exemple.org").text, "    ", "\n").chars().filter(char::is_ascii_digit).collect();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    let r = b.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", wrong)]);
    assert!(html(&r).contains("Ce code n’est pas le bon"));
    let r = b.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", &format!("{} {}", &code[..3], &code[3..]))]);
    assert_eq!(location(&r), "/compte/bienvenue?lang=fr", "« 123 456 » accepté");
    assert!(!b.jar.contains_key(PENDING_COOKIE));
    let protect = b.get("/compte/bienvenue?lang=fr&etape=1");
    assert!(html(&protect).contains("Protégez votre compte") && html(&protect).contains("/compte/double-authentification?lang=fr"));
    let page = b.get("/compte?lang=fr");
    assert!(html(&page).contains("ana@exemple.org") && html(&page).contains("Firefox sur Windows") && html(&page).contains("Cette session"));

    // Activer la double authentification : QR code, clé, code ; puis les codes de secours.
    let setup = b.get("/compte/double-authentification?lang=fr");
    let page = html(&setup);
    assert!(page.contains("<svg") && page.contains("otpauth://totp/KyberNow%20%28share.test%29:ana%40exemple.org?secret="));
    assert!(!page.contains("<?xml"));
    let again = b.get("/compte/double-authentification?lang=fr");
    assert_eq!(between(page, "w-cle\">", "<"), between(html(&again), "w-cle\">", "<"), "même secret d’un essai à l’autre");
    let r = b.post("/compte/double-authentification?lang=fr", &[("code", "123")]);
    assert!(html(&r).contains("Ce code n’est pas le bon"));
    let code = w.totp_code("ana@exemple.org", 0);
    let r = b.post("/compte/double-authentification?lang=fr", &[("code", &code)]);
    let page = html(&r).to_string();
    assert!(page.contains("codes de secours"));
    let codes: Vec<String> = page.split("<li>").skip(1).map(|li| li.split('<').next().unwrap().to_string()).collect();
    assert_eq!(codes.len(), RECOVERY_CODES);
    assert!(codes.iter().all(|c| c.len() == 9 && c.as_bytes()[4] == b'-'));
    assert_eq!(w.mail("ana@exemple.org").subject, "Une application de codes protège votre compte");
    assert!(html(&b.get("/compte?lang=fr")).contains("10 codes de secours restants"));

    // Se déconnecter, se reconnecter : le code est demandé.
    let r = b.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(location(&r), "/compte/connexion?lang=fr");
    assert!(!b.jar.contains_key(SESSION_COOKIE));
    assert_eq!(location(&b.get("/compte")), "/compte/connexion?lang=fr");
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/code?lang=fr");
    assert_eq!(location(&b.get("/compte?lang=fr")), "/compte/code?lang=fr", "demi-session : rien d’autre que le code");
    let half = b.jar[SESSION_COOKIE].clone();
    // Le code de l'activation ne repasse pas.
    let r = b.post("/compte/code?lang=fr", &[("code", &code)]);
    assert!(html(&r).contains("Ce code n’est pas le bon"));
    w.advance(30);
    let r = b.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr");
    assert_ne!(b.jar[SESSION_COOKIE], half, "nouveau jeton après la double authentification");
    assert_eq!(w.acc.db().session(&token_hash(&half), w.now()).unwrap(), None, "la demi-session est fermée");
    assert!(!b.jar.contains_key(TRUST_COOKIE));

    // Un code de secours, une seule fois.
    b.post("/compte/deconnexion?lang=fr", &[]);
    b.sign_in("ana@exemple.org", PASSWORD);
    assert!(html(&b.get("/compte/code?lang=fr&secours=1")).contains("name=\"secours\""));
    let r = b.post("/compte/code?lang=fr", &[("secours", &codes[0].to_uppercase())]);
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr");
    b.post("/compte/deconnexion?lang=fr", &[]);
    b.sign_in("ana@exemple.org", PASSWORD);
    let r = b.post("/compte/code?lang=fr", &[("secours", &codes[0])]);
    assert!(html(&r).contains("Ce code a déjà servi"), "déjà servi");
    w.advance(30);
    // « Ne plus demander sur cet appareil pendant 30 jours ».
    let r = b.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0)), ("confiance", "1")]);
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr");
    assert!(b.jar.contains_key(TRUST_COOKIE));
    b.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr", "navigateur de confiance");
    // Un autre navigateur, lui, donne le code.
    let mut other = w.browser_at("198.51.100.7");
    assert_eq!(location(&other.sign_in("ana@exemple.org", PASSWORD)), "/compte/code?lang=fr");
    // Trente jours plus tard, le code revient.
    w.advance(TRUST_SECS + 1);
    b.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/code?lang=fr");
    w.advance(30);
    b.post("/compte/code?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);

    // Nouveaux codes de secours, puis couper : avec le mot de passe.
    let r = b.post("/compte/codes-de-secours?lang=fr", &[("password", "pas le bon")]);
    assert!(html(&r).contains("Mot de passe incorrect"));
    let r = b.post("/compte/codes-de-secours?lang=fr", &[("password", PASSWORD)]);
    let fresh: Vec<&str> = html(&r).split("<li>").skip(1).map(|li| li.split('<').next().unwrap()).collect();
    assert_eq!(fresh.len(), RECOVERY_CODES);
    assert!(!fresh.contains(&codes[1].as_str()), "les anciens codes ne valent plus");
    let r = b.post("/compte/double-authentification/couper?lang=fr", &[("password", PASSWORD)]);
    assert!(html(&r).contains("Application de codes coupée"));
    assert_eq!(w.mail("ana@exemple.org").subject, "L’application de codes de votre compte est coupée");
    b.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    // Le journal du compte garde les étapes, sans adresse e-mail ni jeton.
    let kinds: Vec<String> = w.acc.db().audit_of(1).unwrap().into_iter().map(|(k, _)| k).collect();
    for k in ["inscription", "adresse_verifiee", "double_authentification_activee", "connexion_code_de_secours", "double_authentification_coupee", "deconnexion"] {
        assert!(kinds.iter().any(|x| x == k), "{k} dans le journal");
    }
}

#[test]
fn cookies_de_session() {
    let w = world(true);
    let mut b = w.browser();
    let r = b.get("/compte/connexion");
    let csrf = r.cookies.iter().find(|c| c.starts_with(CSRF_COOKIE)).unwrap();
    assert!(csrf.ends_with("; Path=/; Secure; HttpOnly; SameSite=Lax"));
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let r = b.sign_in("bob@exemple.org", PASSWORD);
    let session = r.cookies.iter().find(|c| c.starts_with(SESSION_COOKIE)).unwrap();
    assert!(session.contains("; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=2592000"), "{session}");
    let token = &b.jar[SESSION_COOKIE];
    assert_eq!(token.len(), 43, "256 bits");
    // La base garde l'empreinte, pas le jeton.
    let db = w.acc.db();
    assert!(db.session(token.as_bytes(), w.now()).unwrap().is_none());
    assert!(db.session(&token_hash(token), w.now()).unwrap().is_some());
}

#[test]
fn verification_par_le_lien() {
    let w = world(true);
    let mut a = w.browser();
    a.post("/compte/inscription?lang=en", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let mail = w.mail("ana@exemple.org");
    assert!(mail.subject.starts_with("Your KyberNow code"), "e-mail dans la langue de la page");
    let link = between(&mail.text, "https://share.test", "\n").to_string();
    assert!(link.starts_with("/compte/verifier?jeton=") && link.ends_with("&lang=en"));
    // Ouvert ailleurs (le téléphone) : l'adresse est vérifiée, pas de session.
    let mut phone = w.browser();
    let r = phone.get(&link);
    assert!(html(&r).contains("Address verified"));
    assert!(!phone.jar.contains_key(SESSION_COOKIE));
    assert!(phone.get(&link).status == 400, "le lien ne sert qu’une fois");
    // Ouvert dans le navigateur de l'inscription : la session s'ouvre.
    let mut b = w.browser();
    b.post("/compte/inscription?lang=fr", &[("name", "Bob"), ("email", "bob@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let link = between(&w.mail("bob@exemple.org").text, "https://share.test", "\n").to_string();
    assert_eq!(location(&b.get(&link)), "/compte/bienvenue?lang=fr");
    assert!(b.jar.contains_key(SESSION_COOKIE));
    // Un lien expiré.
    let mut c = w.browser();
    c.post("/compte/inscription?lang=fr", &[("name", "Cléo"), ("email", "cleo@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let link = between(&w.mail("cleo@exemple.org").text, "https://share.test", "\n").to_string();
    w.advance(VERIFY_SECS + 1);
    assert_eq!(c.get(&link).status, 400);
}

#[test]
fn renvoyer_et_changer_d_adresse() {
    let w = world(true);
    let mut b = w.browser();
    b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let r = b.post("/compte/verifier?lang=fr", &[("action", "renvoyer")]);
    assert!(html(&r).contains("Un nouvel e-mail vient de partir"));
    assert_eq!(w.outbox.count_to("ana@exemple.org"), 2);
    // Trois e-mails par quart d'heure vers une même adresse, au plus ; la page reste la même.
    b.post("/compte/verifier?lang=fr", &[("action", "renvoyer")]);
    b.post("/compte/verifier?lang=fr", &[("action", "renvoyer")]);
    assert_eq!(w.outbox.count_to("ana@exemple.org"), 3);
    // Changer d'adresse : le code part à la nouvelle.
    assert!(html(&b.get("/compte/verifier?lang=fr&changer=1")).contains("Garder l’adresse d’avant"));
    let r = b.post("/compte/verifier?lang=fr", &[("action", "changer"), ("email", "ana.m@exemple.org")]);
    assert!(html(&r).contains("<b>ana.m@exemple.org</b>"));
    let code: String = between(&w.mail("ana.m@exemple.org").text, "    ", "\n").chars().filter(char::is_ascii_digit).collect();
    assert_eq!(location(&b.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", &code)])), "/compte/bienvenue?lang=fr");
    assert!(w.acc.db().account_by_email("ana@exemple.org").unwrap().is_none());
}

#[test]
fn reponses_identiques_qu_un_compte_existe_ou_non() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut b = w.browser();
    // Connexion : même page pour un mauvais mot de passe et une adresse inconnue.
    let wrong = b.sign_in("ana@exemple.org", "pas le bon mot de passe");
    let unknown = b.sign_in("ana@exemple.org".replace("ana", "zoe").as_str(), "pas le bon mot de passe");
    assert_eq!(wrong.status, unknown.status);
    let same = |page: &str, email: &str| page.replace(email, "X@");
    assert_eq!(same(html(&wrong), "ana@"), same(html(&unknown), "zoe@"));
    assert!(html(&wrong).contains("L’adresse et le mot de passe ne vont pas ensemble"));
    // Oubli : toujours la même réponse.
    let known = b.post("/compte/oubli?lang=fr", &[("email", "ana@exemple.org")]);
    let unknown = b.post("/compte/oubli?lang=fr", &[("email", "zoe@exemple.org")]);
    assert_eq!(html(&known), html(&unknown));
    assert!(html(&known).contains("Si un compte existe à cette adresse, un lien vient d’y partir."));
    assert_eq!(w.outbox.count_to("ana@exemple.org"), 1);
    assert_eq!(w.outbox.count_to("zoe@exemple.org"), 0);
    // Inscription d'une adresse prise : même suite, et un e-mail au titulaire.
    let mut c = w.browser_at("198.51.100.9");
    let taken = c.post("/compte/inscription?lang=fr", &[("name", "Intrus"), ("email", "ANA@exemple.org"), ("password", "un autre mot de passe"), ("conditions", "1")]);
    let mut d = w.browser_at("198.51.100.10");
    let fresh = d.post("/compte/inscription?lang=fr", &[("name", "Zoé"), ("email", "zoe@exemple.org"), ("password", "un autre mot de passe"), ("conditions", "1")]);
    assert_eq!(location(&taken), location(&fresh));
    assert_eq!(w.mail("ana@exemple.org").subject, "Vous avez déjà un compte KyberNow");
    assert!(html(&c.get("/compte/verifier?lang=fr")).contains("<b>ana@exemple.org</b>"));
    let r = c.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", "123456")]);
    assert!(html(&r).contains("Ce code n’est pas le bon"));
    // Le compte d'Ana n'a pas bougé.
    assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
}

#[test]
fn mot_de_passe_oublie_ferme_les_autres_sessions() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut laptop = w.browser();
    assert_eq!(location(&laptop.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    let mut phone = w.browser_at("198.51.100.7");
    phone.post("/compte/oubli?lang=fr", &[("email", " Ana@Exemple.org ")]);
    let mail = w.mail("ana@exemple.org");
    assert_eq!(mail.subject, "Choisir un nouveau mot de passe");
    let link = between(&mail.text, "https://share.test", "\n").to_string();
    assert!(link.starts_with("/compte/nouveau-mot-de-passe?jeton="));
    let token = between(&link, "jeton=", "&").to_string();
    let page = phone.get(&link);
    assert!(html(&page).contains(&format!(r#"name="jeton" value="{token}""#)));
    let r = phone.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "court")]);
    assert!(html(&r).contains("10 caractères au moins"));
    let r = phone.post("/compte/nouveau-mot-de-passe?lang=fr", &[("jeton", &token), ("password", "lune verte et sel")]);
    assert!(html(&r).contains("Mot de passe changé"));
    assert_eq!(w.mail("ana@exemple.org").subject, "Le mot de passe de votre compte a changé");
    // Les autres sessions sont fermées ; l'ancien mot de passe ne vaut plus ; le lien non plus.
    assert_eq!(location(&laptop.get("/compte?lang=fr")), "/compte/connexion?lang=fr");
    assert!(html(&laptop.sign_in("ana@exemple.org", PASSWORD)).contains("ne vont pas ensemble"));
    assert_eq!(location(&laptop.sign_in("ana@exemple.org", "lune verte et sel")), "/compte/ordinateurs?lang=fr");
    assert_eq!(phone.get(&link).status, 400);
    // Un lien vaut une heure.
    phone.post("/compte/oubli?lang=fr", &[("email", "ana@exemple.org")]);
    let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
    w.advance(RESET_SECS + 1);
    assert_eq!(phone.get(&link).status, 400);
}

#[test]
fn limites_d_essais() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    // 5 essais par compte en 15 minutes : le sixième est refusé, même avec le bon mot de passe.
    let mut b = w.browser();
    for _ in 0..5 {
        assert_eq!(b.sign_in("ana@exemple.org", "mauvais mot de passe").status, 200);
    }
    let r = b.sign_in("ana@exemple.org", PASSWORD);
    assert_eq!(r.status, 429);
    assert!(r.retry_after.is_some() && html(&r).contains("Trop d’essais"));
    // Du même réseau aussi ; d'un autre réseau, le titulaire passe (REL-08).
    assert_eq!(w.browser_at("192.0.2.77").sign_in("ana@exemple.org", PASSWORD).status, 429);
    assert_eq!(location(&w.browser_at("198.51.100.1").sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    // Une adresse e-mail sans compte se comporte de même.
    let mut c = w.browser_at("198.51.100.2");
    for _ in 0..5 {
        assert_eq!(c.sign_in("zoe@exemple.org", "mauvais mot de passe").status, 200);
    }
    assert_eq!(c.sign_in("zoe@exemple.org", "mauvais mot de passe").status, 429);
    // 10 essais par adresse IP, toutes adresses e-mail confondues.
    let mut d = w.browser_at("203.0.113.5");
    for i in 0..10 {
        assert_eq!(d.sign_in(&format!("x{i}@exemple.org"), "mauvais mot de passe").status, 200);
    }
    assert_eq!(d.sign_in("y@exemple.org", "mauvais mot de passe").status, 429);
    // Les codes de vérification : 5 erreurs, puis le code ne vaut plus.
    let mut e = w.browser_at("203.0.113.6");
    e.post("/compte/inscription?lang=fr", &[("name", "Léa"), ("email", "lea@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let code: String = between(&w.mail("lea@exemple.org").text, "    ", "\n").chars().filter(char::is_ascii_digit).collect();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        assert!(html(&e.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", wrong)])).contains("Ce code n’est pas le bon"));
    }
    let r = e.post("/compte/verifier?lang=fr", &[("action", "code"), ("code", &code)]);
    assert_eq!(r.status, 429, "cinq essais de code par compte en 15 minutes");
    // Le mot de passe oublié : 10 demandes par adresse IP.
    let mut f = w.browser_at("203.0.113.7");
    for _ in 0..10 {
        assert_eq!(f.post("/compte/oubli?lang=fr", &[("email", "zoe@exemple.org")]).status, 200);
    }
    assert_eq!(f.post("/compte/oubli?lang=fr", &[("email", "zoe@exemple.org")]).status, 429);
}

#[test]
fn csrf_et_formulaires_d_un_autre_site() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut b = w.browser();
    b.get("/compte/connexion");
    let r = b.post("/compte/connexion?lang=fr", &[("email", "ana@exemple.org"), ("password", PASSWORD), ("csrf", "faux")]);
    assert_eq!(r.status, 403);
    assert!(html(&r).contains("Le formulaire a expiré"));
    // Sans le cookie : refusé.
    let csrf = w.acc.keys.sign(format!("csrf:{}", b.jar[CSRF_COOKIE]).as_bytes());
    b.jar.remove(CSRF_COOKIE);
    assert_eq!(b.post("/compte/connexion?lang=fr", &[("email", "ana@exemple.org"), ("password", PASSWORD), ("csrf", &csrf)]).status, 403);
    // D'un autre site : refusé, même avec le bon jeton.
    let mut c = w.browser();
    c.cross_site = true;
    assert_eq!(c.sign_in("ana@exemple.org", PASSWORD).status, 403);
    c.cross_site = false;
    assert_eq!(location(&c.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    // Fermer une autre session.
    let mut other = w.browser_at("198.51.100.3");
    other.sign_in("ana@exemple.org", PASSWORD);
    let page = c.get("/compte?lang=fr");
    let id = between(html(&page), r#"name="id" value=""#, "\"").to_string();
    let r = c.post("/compte/sessions/fermer?lang=fr", &[("id", &id)]);
    assert!(html(&r).contains("Session fermée"));
    assert_eq!(location(&other.get("/compte?lang=fr")), "/compte/connexion?lang=fr");
    // Les sessions d'un autre compte ne se ferment pas d'ici.
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let mut bob = w.browser_at("198.51.100.4");
    bob.sign_in("bob@exemple.org", PASSWORD);
    let bob_id = w.acc.db().sessions(2, w.now()).unwrap()[0].id.to_string();
    c.post("/compte/sessions/fermer?lang=fr", &[("id", &bob_id)]);
    assert_eq!(bob.get("/compte?lang=fr").status, 200);
}

#[test]
fn sans_smtp_l_administrateur_cree_les_comptes() {
    let w = world(false);
    let mut b = w.browser();
    let sign_in = b.get("/compte/connexion?lang=fr");
    assert!(!html(&sign_in).contains("En créer un") && !html(&sign_in).contains("Mot de passe oublié"));
    assert!(html(&b.get("/compte/inscription?lang=fr")).contains("son administrateur qui crée les comptes"));
    assert_eq!(b.post("/compte/inscription?lang=fr", &[("name", "A"), ("email", "a@exemple.org"), ("password", PASSWORD)]).status, 403);
    assert!(w.acc.db().account_by_email("a@exemple.org").unwrap().is_none());
    assert!(html(&b.get("/compte/oubli?lang=fr")).contains("demandez à son administrateur"));
    // `kybernow-relay accounts add` : un compte vérifié.
    assert!(w.acc.add_verified("a@exemple.org", "A", "court").is_err());
    assert!(w.acc.add_verified("pas une adresse", "A", PASSWORD).is_err());
    w.acc.add_verified("A@Exemple.org", "A", PASSWORD).unwrap();
    assert!(w.acc.add_verified("a@exemple.org", "A", PASSWORD).is_err(), "adresse déjà prise");
    assert_eq!(location(&b.sign_in("a@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
}

#[test]
fn depuis_une_app() {
    let w = world(true);
    let mut b = w.browser();
    let page = b.get("/compte/connexion?lang=fr&appareil=salon-tv");
    assert!(!html(&page).contains("En créer un"));
    assert!(html(&page).contains("action=\"/compte/connexion?lang=fr&appareil=salon-tv\""));
    let refused = b.get("/compte/inscription?lang=fr&appareil=salon-tv");
    assert!(html(&refused).contains("dans un navigateur"));
    let r = b.post("/compte/inscription?lang=fr&appareil=salon-tv", &[("name", "A"), ("email", "a@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    assert_eq!(r.status, 403);
    assert!(w.acc.db().account_by_email("a@exemple.org").unwrap().is_none());
    // Le nom de l'appareil est encodé dans les liens (lot 3) ; un nom vide ou avec un caractère de contrôle est ignoré.
    let named = b.get("/compte/connexion?lang=fr&appareil=%3Cb%3E%20de%20L%C3%A9a");
    assert!(html(&named).contains("action=\"/compte/connexion?lang=fr&appareil=%3Cb%3E%20de%20L%C3%A9a\"") && !html(&named).contains("<b> de"));
    assert!(html(&b.get("/compte/connexion?lang=fr&appareil=a%0Ab")).contains("En créer un"));
    assert!(html(&b.get("/compte/connexion?lang=fr&appareil=%20")).contains("En créer un"));
}

#[test]
fn pages_inconnues_et_methodes() {
    let w = world(true);
    let mut b = w.browser();
    assert_eq!(b.get("/compte/rien").status, 404);
    assert_eq!(b.request(Method::Other, "/compte", &[]).status, 405);
    assert_eq!(location(&b.get("/compte/")), "/compte/connexion?lang=fr");
    assert_eq!(location(&b.get("/compte/verifier")), "/compte/connexion?lang=fr", "pas d’adresse en attente");
    assert_eq!(location(&b.get("/compte/double-authentification")), "/compte/connexion?lang=fr");
    assert_eq!(location(&b.get("/compte/code")), "/compte/connexion?lang=fr");
}

#[test]
fn formulaires_et_appareils() {
    assert_eq!(
        parse_pairs("email=ana%40exemple.org&password=a+b%2Bc&vide=&x"),
        vec![("email".into(), "ana@exemple.org".into()), ("password".into(), "a b+c".into()), ("vide".into(), "".into()), ("x".into(), "".into())]
    );
    assert_eq!(parse_pairs("a=%E2%80%AF%zz%4"), vec![("a".into(), "\u{202F}%zz%4".into())]);
    assert_eq!(parse_cookies("a=1; __Host-kn_session=abc ;b"), vec![("a".into(), "1".into()), ("__Host-kn_session".into(), "abc".into())]);
    assert_eq!(device_name("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1"), "Safari, iPhone");
    assert_eq!(device_name("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36 Edg/130.0"), "Edge, Mac");
    assert_eq!(device_name("Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Mobile Safari/537.36"), "Chrome, Android");
    assert_eq!(device_name("curl/8"), "");
}

#[test]
fn les_essais_reussis_ne_comptent_pas() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let mut b = w.browser();
    for _ in 0..12 {
        assert_eq!(location(&b.sign_in("ana@exemple.org", PASSWORD)), "/compte/ordinateurs?lang=fr");
    }
}

// Lot 2 (rattachement) et moitié relais du lot 3 (appareils) : à part, pour ne pas mêler les fusions.
mod deplacer;
mod invitations;
mod lot2;
mod lot45;
mod limites;
mod lot6;
mod delegation;
mod noms_hostiles;
mod reauth;
mod demo;
mod sso;
mod sso_comptes;
mod retours_0312;
mod espace_090;
mod ecran;
// --- Lot 1b : passkeys, conditions, export, suppression ---------------------------

use super::passkeys::tests::Authenticator;
use crate::accounts::orgs::{Kind, Role};
use kybernow_tunnel::webauthn::{ED25519, ES256};

impl World {
    fn account_id(&self, email: &str) -> i64 {
        self.acc.db().account_by_email(email).unwrap().unwrap().id
    }
}

impl Browser {
    /// Ajoute une passkey depuis la page du compte (ce que fait `passkey.js`).
    fn add_passkey(&mut self, auth: &Authenticator) -> Reply {
        let page = self.get("/compte?lang=fr");
        let challenge = between(html(&page), r#"data-passkey="create" data-challenge=""#, "\"").to_string();
        let (client, object) = auth.create(&challenge);
        self.post("/compte/passkeys/ajouter?lang=fr", &[("client_data", &b64(&client)), ("attestation", &b64(&object)), ("transports", "internal,hybrid")])
    }

    /// Envoie une assertion faite sur le défi de la page `page`.
    fn passkey(&mut self, page: &str, target: &str, auth: &mut Authenticator, extra: &[(&str, &str)]) -> Reply {
        let mut page = self.get(page);
        // À la connexion, le bouton mène à « Suivez votre appareil », qui porte le défi.
        if html(&page).contains(" data-passkey-link") {
            page = self.get(target);
        }
        let challenge = between(html(&page), r#"data-passkey="get" data-challenge=""#, "\"").to_string();
        let a = auth.get(&challenge);
        self.post_assertion(target, &a, extra)
    }

    fn post_assertion(&mut self, target: &str, a: &super::passkeys::Assertion, extra: &[(&str, &str)]) -> Reply {
        let fields = [
            ("credential", b64(&a.credential)),
            ("client_data", b64(&a.client_data)),
            ("authenticator", b64(&a.authenticator)),
            ("signature", b64(&a.signature)),
            ("user", b64(&a.user)),
        ];
        let mut form: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
        form.extend_from_slice(extra);
        self.post(target, &form)
    }
}

#[test]
fn passkeys_ajout_connexion_renommer_retirer() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let ana = w.account_id("ana@exemple.org");
    let mut b = w.browser();
    b.sign_in("ana@exemple.org", PASSWORD);
    // La page du compte propose d'en ajouter une (formulaire caché sans script).
    let page = b.get("/compte?lang=fr");
    assert!(html(&page).contains("Ajouter une passkey") && html(&page).contains("/assets/passkey.js?v="));
    let user = w.acc.db().webauthn_user(ana).unwrap();
    assert!(html(&page).contains(&format!(r#"data-user-id="{}""#, b64(&user))));
    let mut auth = Authenticator::new(ES256, "https://share.test");
    auth.user = user.clone();
    let r = b.add_passkey(&auth);
    assert!(html(&r).contains("Passkey ajoutée") && html(&r).contains("Firefox sur Windows") && html(&r).contains("jamais utilisée"));
    assert_eq!(w.mail("ana@exemple.org").subject, "Une passkey ajoutée à votre compte");
    // Déjà là : exclue du prochain ajout.
    assert!(html(&b.get("/compte?lang=fr")).contains(&format!(r#"data-exclude="{}""#, b64(&auth.credential))));
    // Un défi d'ajout ne sert qu'une fois, et seulement dans son navigateur.
    let page = b.get("/compte?lang=fr");
    let challenge = between(html(&page), r#"data-passkey="create" data-challenge=""#, "\"").to_string();
    let second = Authenticator::new(ED25519, "https://share.test");
    let (client, object) = second.create(&challenge);
    let form = [("client_data", b64(&client)), ("attestation", b64(&object))];
    let form: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let mut other = w.browser_at("198.51.100.20");
    other.sign_in("ana@exemple.org", PASSWORD);
    assert!(html(&other.post("/compte/passkeys/ajouter?lang=fr", &form)).contains("La passkey n’a pas abouti"), "autre navigateur");
    assert!(html(&b.post("/compte/passkeys/ajouter?lang=fr", &form)).contains("Passkey ajoutée"));
    assert!(html(&b.post("/compte/passkeys/ajouter?lang=fr", &form)).contains("La passkey n’a pas abouti"), "rejeu");
    // Une passkey d'un autre site, ou sans vérification de l'utilisateur : refusée.
    assert!(html(&b.add_passkey(&Authenticator::new(ES256, "https://ailleurs.test"))).contains("La passkey n’a pas abouti"));
    let mut no_uv = Authenticator::new(ES256, "https://share.test");
    no_uv.flags = 0x01;
    assert!(html(&b.add_passkey(&no_uv)).contains("La passkey n’a pas abouti"));
    assert_eq!(w.acc.db().passkeys(ana).unwrap().len(), 2);

    // La double authentification est active ; la passkey en tient lieu.
    let setup = b.get("/compte/double-authentification?lang=fr");
    assert!(html(&setup).contains("<svg"));
    b.post("/compte/double-authentification?lang=fr", &[("code", &w.totp_code("ana@exemple.org", 0))]);
    b.post("/compte/deconnexion?lang=fr", &[]);
    let sign_in = b.get("/compte/connexion?lang=fr");
    assert!(html(&sign_in).contains("Continuer avec une passkey"));
    let r = b.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut auth, &[]);
    assert_eq!(location(&r), "/compte/ordinateurs?lang=fr", "pas de code : la passkey vaut double authentification");
    assert!(html(&b.get("/compte?lang=fr")).contains("utilisée aujourd’hui"));
    assert_eq!(w.acc.db().passkey_by_credential(&auth.credential).unwrap().unwrap().counter, 1);
    // Rejouée (même défi, même signature) : refusée.
    b.post("/compte/deconnexion?lang=fr", &[]);
    let page = b.get("/compte/connexion/passkey?lang=fr");
    let challenge = between(html(&page), r#"data-passkey="get" data-challenge=""#, "\"").to_string();
    let a = auth.get(&challenge);
    assert_eq!(location(&b.post_assertion("/compte/connexion/passkey?lang=fr", &a, &[])), "/compte/ordinateurs?lang=fr");
    b.post("/compte/deconnexion?lang=fr", &[]);
    let r = b.post_assertion("/compte/connexion/passkey?lang=fr", &a, &[]);
    assert!(html(&r).contains("La passkey n’a pas abouti") && !b.jar.contains_key(SESSION_COOKIE));
    // Le défi d'un autre navigateur ne sert pas ici.
    let mut thief = w.browser_at("203.0.113.40");
    let r = thief.post_assertion("/compte/connexion/passkey?lang=fr", &auth.get(&challenge), &[]);
    assert!(html(&r).contains("La passkey n’a pas abouti"));
    // Une passkey inconnue.
    let mut stranger = Authenticator::new(ES256, "https://share.test");
    assert!(html(&b.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut stranger, &[])).contains("La passkey n’a pas abouti"));
    // Une passkey copiée : son compteur recule.
    auth.counter = 0;
    assert!(html(&b.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut auth, &[])).contains("La passkey n’a pas abouti"));
    auth.counter = 10;
    assert_eq!(location(&b.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut auth, &[])), "/compte/ordinateurs?lang=fr");

    // Renommer, retirer ; pas celles d'un autre compte.
    let id = w.acc.db().passkey_by_credential(&auth.credential).unwrap().unwrap().id.to_string();
    let r = b.post("/compte/passkeys/renommer?lang=fr", &[("id", &id), ("name", "  Téléphone <b>  ")]);
    assert!(html(&r).contains("Passkey renommée") && html(&r).contains("Téléphone &lt;b&gt;"));
    assert!(html(&b.post("/compte/passkeys/renommer?lang=fr", &[("id", &id), ("name", "  ")])).contains("Entrez votre nom"));
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let mut bob = w.browser_at("198.51.100.30");
    bob.sign_in("bob@exemple.org", PASSWORD);
    bob.post("/compte/passkeys/renommer?lang=fr", &[("id", &id), ("name", "volée")]);
    bob.post("/compte/passkeys/retirer?lang=fr", &[("id", &id)]);
    assert_eq!(w.acc.db().passkey_by_credential(&auth.credential).unwrap().unwrap().name, "Téléphone <b>");
    let r = b.post("/compte/passkeys/retirer?lang=fr", &[("id", &id)]);
    assert!(html(&r).contains("Passkey retirée") && !html(&r).contains("Téléphone"));
    b.post("/compte/deconnexion?lang=fr", &[]);
    assert!(html(&b.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut auth, &[])).contains("La passkey n’a pas abouti"));
    let kinds: Vec<String> = w.acc.db().audit_of(ana).unwrap().into_iter().map(|(k, _)| k).collect();
    for k in ["passkey_ajoutee", "connexion_passkey", "passkey_renommee", "passkey_retiree"] {
        assert!(kinds.iter().any(|x| x == k), "{k} dans le journal");
    }
    // Cinq échecs d'une adresse bloquent cette adresse, pas les passkeys des autres.
    let mut noisy = w.browser_at("203.0.113.70");
    for _ in 0..5 {
        assert_eq!(noisy.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut stranger, &[]).status, 200);
    }
    assert_eq!(noisy.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut stranger, &[]).status, 429);
    let mut other_key = Authenticator::new(ES256, "https://share.test");
    let mut owner = w.browser_at("198.51.100.71");
    owner.sign_in("bob@exemple.org", PASSWORD);
    owner.add_passkey(&other_key);
    owner.post("/compte/deconnexion?lang=fr", &[]);
    assert_eq!(location(&owner.passkey("/compte/connexion?lang=fr", "/compte/connexion/passkey?lang=fr", &mut other_key, &[])), "/compte/ordinateurs?lang=fr");
    // Sans connexion, rien ne passe.
    let mut anon = w.browser_at("203.0.113.41");
    assert_eq!(location(&anon.post("/compte/passkeys/retirer?lang=fr", &[("id", "1")])), "/compte/connexion?lang=fr");
    assert_eq!(location(&anon.post("/compte/export?lang=fr", &[])), "/compte/connexion?lang=fr");
    assert_eq!(location(&anon.get("/compte/supprimer?lang=fr")), "/compte/connexion?lang=fr");
}

#[test]
fn proteger_propose_la_passkey() {
    let w = world(true);
    let mut b = w.browser();
    b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
    assert_eq!(location(&b.get(&link)), "/compte/bienvenue?lang=fr");
    let page = b.get("/compte/bienvenue?lang=fr&etape=1");
    assert!(html(&page).contains("Une passkey remplace le mot de passe") && html(&page).contains(r#"data-passkey="create""#));
    let auth = Authenticator::new(ED25519, "https://share.test");
    let challenge = between(html(&page), r#"data-passkey="create" data-challenge=""#, "\"").to_string();
    let (client, object) = auth.create(&challenge);
    // Depuis le tour d'accueil (`suite=bienvenue`) : l'étape suivante.
    let r = b.post("/compte/passkeys/ajouter?lang=fr", &[("client_data", &b64(&client)), ("attestation", &b64(&object)), ("suite", "bienvenue")]);
    assert_eq!(location(&r), "/compte/bienvenue?lang=fr&etape=2");
    let page = b.get("/compte/bienvenue?lang=fr&etape=1");
    assert!(html(&page).contains("Votre compte est protégé") && !html(&page).contains(r#"data-passkey="create""#));
    // Le tour fini, « Ordinateurs » s'ouvre directement ; vers une famille, la page de création.
    assert_eq!(location(&b.get("/compte/ordinateurs?lang=fr")), "/compte/bienvenue?lang=fr");
    assert_eq!(location(&b.post("/compte/bienvenue?lang=fr", &[("suite", "famille")])), "/compte/organisations/creer?lang=fr&genre=famille");
    assert_eq!(b.get("/compte/ordinateurs?lang=fr").status, 200);
    let page = b.get("/compte/organisations/creer?lang=fr&genre=famille");
    assert!(html(&page).contains("Pour qui est-ce") && html(&page).contains(r#"name="genre" value="famille" checked"#));
    let r = b.post("/compte/organisations/creer?lang=fr", &[("genre", "famille"), ("nom", "Famille Martin")]);
    assert!(html(&r).contains("Famille Martin") && html(&r).contains("Vous êtes propriétaire"));
    assert_eq!(w.acc.db().orgs_of(1).unwrap()[0].0.kind, super::super::orgs::Kind::Family);
    let page = b.get("/compte/familles?lang=fr");
    assert!(html(&page).contains("Vous la gérez") && html(&page).contains("Famille Martin"));
    assert_eq!(b.get("/compte/personnes?lang=fr").status, 200);
}

#[test]
fn conditions_acceptees_a_l_inscription() {
    let w = world(true);
    let mut b = w.browser();
    let page = b.get("/compte/inscription?lang=fr");
    assert!(html(&page).contains(r#"name="conditions" value="1" required"#) && html(&page).contains(r#"href="/conditions?lang=fr""#));
    let r = b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD)]);
    assert!(html(&r).contains("Cochez cette case"));
    assert!(w.acc.db().account_by_email("ana@exemple.org").unwrap().is_none());
    b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let id = w.account_id("ana@exemple.org");
    let crate::accounts::store::Terms { terms, terms_at, privacy, privacy_at } = w.acc.db().terms(id).unwrap();
    assert_eq!(terms.as_deref(), Some(crate::legal::Doc::Terms.version()));
    assert_eq!(privacy.as_deref(), Some(crate::legal::Doc::Privacy.version()));
    assert_eq!((terms_at, privacy_at), (Some(T0), Some(T0)));
    // Un compte créé par l'administrateur du relais n'a rien accepté.
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    let bob = w.account_id("bob@exemple.org");
    assert_eq!(w.acc.db().terms(bob).unwrap().terms, None);
}

#[test]
fn comptes_jamais_verifies_effaces() {
    let w = world(true);
    let mut b = w.browser();
    b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    w.advance(6 * 86_400);
    w.acc.sweep();
    assert!(w.acc.db().account_by_email("ana@exemple.org").unwrap().is_some());
    w.advance(86_400);
    w.acc.sweep();
    assert!(w.acc.db().account_by_email("ana@exemple.org").unwrap().is_none(), "sept jours sans vérification");
    assert!(w.acc.db().account_by_email("bob@exemple.org").unwrap().is_some());
    // L'adresse est de nouveau libre.
    let mut c = w.browser_at("198.51.100.50");
    c.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    assert!(w.acc.db().account_by_email("ana@exemple.org").unwrap().is_some());
}

#[test]
fn export_des_donnees() {
    let w = world(true);
    let mut b = w.browser();
    b.post("/compte/inscription?lang=fr", &[("name", "Ana"), ("email", "ana@exemple.org"), ("password", PASSWORD), ("conditions", "1")]);
    let link = between(&w.mail("ana@exemple.org").text, "https://share.test", "\n").to_string();
    b.get(&link);
    b.add_passkey(&Authenticator::new(ES256, "https://share.test"));
    let page = b.get("/compte?lang=fr");
    assert!(html(&page).contains("Télécharger mes données"));
    let r = b.post("/compte/export?lang=fr", &[]);
    assert_eq!(r.status, 200);
    let file = r.download.expect("un fichier");
    assert_eq!(file.filename, "kybernow-compte.json");
    let data: serde_json::Value = serde_json::from_str(&file.body).unwrap();
    assert_eq!(data["format"], "kybernow-account-export/1");
    assert_eq!(data["account"]["email"], "ana@exemple.org");
    assert_eq!(data["account"]["terms"]["version"], crate::legal::Doc::Terms.version());
    assert_eq!(data["security"]["passkeys"][0]["name"], "Firefox, Windows");
    assert_eq!(data["sessions"][0]["device"], "Firefox, Windows");
    let events: Vec<&str> = data["audit"].as_array().unwrap().iter().map(|e| e["event"].as_str().unwrap()).collect();
    assert!(events.contains(&"inscription") && events.contains(&"export_des_donnees"));
    assert!(!file.body.contains("argon2") && !file.body.contains(PASSWORD));
    // Un envoi d'un autre site ne télécharge rien.
    b.cross_site = true;
    assert_eq!(b.post("/compte/export?lang=fr", &[]).status, 403);
}

#[test]
fn suppression_du_compte() {
    let w = world(true);
    w.acc.add_verified("ana@exemple.org", "Ana", PASSWORD).unwrap();
    let ana = w.account_id("ana@exemple.org");
    let mut b = w.browser();
    b.sign_in("ana@exemple.org", PASSWORD);
    let mut phone = w.browser_at("198.51.100.60");
    phone.sign_in("ana@exemple.org", PASSWORD);
    // Ce qui arrive aux familles et équipes est dit avant, et c'est bien ce qui arrive.
    let (alone, shared) = {
        let db = w.acc.db();
        let lea = db.create_account("lea@exemple.org", "Léa", "h", "fr", Some(0), T0).unwrap().unwrap();
        let hugo = db.create_account("hugo@exemple.org", "Hugo", "h", "fr", Some(0), T0).unwrap().unwrap();
        let alone = db.create_org("Famille Martin", Kind::Family, ana, T0).unwrap();
        db.attach_station_to_org("st-seule", "PC de Rendu", alone.id, Some(ana), None, T0).unwrap();
        let shared = db.create_org("Atelier", Kind::Team, ana, T0).unwrap();
        db.set_member(shared.id, hugo, Role::Member, T0).unwrap();
        db.set_member(shared.id, lea, Role::Admin, T0 + 5).unwrap();
        (alone.id, (shared.id, lea))
    };
    // Sans passkey, le mot de passe seulement.
    let page = b.get("/compte/supprimer?lang=fr");
    assert!(html(&page).contains("Famille Martin est effacée avec PC de Rendu\u{202F}: vous en êtes le seul membre."), "{}", html(&page));
    assert!(html(&page).contains("Atelier garde ses ordinateurs\u{202F}: Léa en devient propriétaire."));
    assert!(html(&page).contains("Supprimer définitivement") && !html(&page).contains("data-passkey"));
    let r = b.post("/compte/supprimer?lang=fr", &[("action", "password"), ("password", "pas le bon")]);
    assert!(html(&r).contains("Mot de passe incorrect"));
    assert!(w.acc.db().account(ana).unwrap().is_some());
    let r = b.post("/compte/supprimer?lang=fr", &[("action", "password"), ("password", PASSWORD)]);
    assert!(html(&r).contains("Compte supprimé"));
    assert!(!b.jar.contains_key(SESSION_COOKIE));
    assert_eq!(w.mail("ana@exemple.org").subject, "Votre compte KyberNow est supprimé");
    assert!(w.acc.db().account(ana).unwrap().is_none());
    assert!(w.acc.db().station("st-seule").unwrap().is_none() && w.acc.db().members(alone).unwrap().is_empty());
    assert!(w.acc.db().members(shared.0).unwrap().iter().any(|m| m.account == shared.1 && m.role == Role::Owner));
    assert!(w.acc.db().audit_of(ana).unwrap().is_empty(), "le journal du compte part avec lui");
    assert_eq!(location(&phone.get("/compte?lang=fr")), "/compte/connexion?lang=fr", "les autres sessions aussi");
    assert!(html(&b.sign_in("ana@exemple.org", PASSWORD)).contains("ne vont pas ensemble"));

    // Avec une passkey : la sienne confirme, pas celle d'un autre compte.
    w.acc.add_verified("bob@exemple.org", "Bob", PASSWORD).unwrap();
    w.acc.add_verified("zoe@exemple.org", "Zoé", PASSWORD).unwrap();
    let bob_id = w.account_id("bob@exemple.org");
    let mut bob = w.browser_at("198.51.100.61");
    bob.sign_in("bob@exemple.org", PASSWORD);
    let mut bob_key = Authenticator::new(ES256, "https://share.test");
    bob_key.user = w.acc.db().webauthn_user(bob_id).unwrap();
    bob.add_passkey(&bob_key);
    let mut zoe = w.browser_at("198.51.100.62");
    zoe.sign_in("zoe@exemple.org", PASSWORD);
    let mut zoe_key = Authenticator::new(ES256, "https://share.test");
    zoe.add_passkey(&zoe_key);
    let page = bob.get("/compte/supprimer?lang=fr");
    assert!(html(&page).contains("Confirmer avec une passkey") && html(&page).contains(&format!(r#"data-allow="{}""#, b64(&bob_key.credential))));
    let r = bob.passkey("/compte/supprimer?lang=fr", "/compte/supprimer?lang=fr", &mut zoe_key, &[("action", "passkey")]);
    assert!(html(&r).contains("La passkey n’a pas abouti"));
    assert!(w.acc.db().account(bob_id).unwrap().is_some());
    let r = bob.passkey("/compte/supprimer?lang=fr", "/compte/supprimer?lang=fr", &mut bob_key, &[("action", "passkey")]);
    assert!(html(&r).contains("Compte supprimé"));
    assert!(w.acc.db().account(bob_id).unwrap().is_none() && w.acc.db().passkey_by_credential(&bob_key.credential).unwrap().is_none());
    assert!(w.acc.db().account_by_email("zoe@exemple.org").unwrap().is_some());
}
