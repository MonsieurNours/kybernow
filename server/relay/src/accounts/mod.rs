//! Les comptes KyberNow sur le relais (docs/comptes.md, « Lot 1 : comptes sur
//! le relais ») : la base ([`store`]), les mots de passe ([`password`]), la
//! double authentification ([`totp`]), les e-mails ([`mail`]), les pages
//! `/compte/…` ([`pages`]) et leur aiguillage ([`web`]).
//!
//! Lot 1b : les passkeys (`passkeys.rs`), l'export des données et la
//! suppression du compte (`data.rs`), deux modules enfants de [`web`] ; la
//! version des conditions acceptées ([`crate::legal`]) ; l'effacement des
//! comptes jamais vérifiés ([`store::UNVERIFIED_SECS`]).
//!
//! Lot 2 : la clé de signature et les Stations rattachées ([`stations`]) ;
//! moitié relais du lot 3 : les appareils connectés et les jetons d'accès
//! ([`devices`]).
//!
//! Lot 4 : les personnes et leurs droits ([`people`]) ; lot 5 : les
//! organisations, groupes, journal et jetons d'enrôlement ([`orgs`]). La
//! console (« Ordinateurs », « Personnes », « Organisation », « Déployer des
//! Stations ») est dans `web/console.rs` et `web/org_pages.rs`.
//!
//! Migration 7 : les liens d'accès ([`links`], `web/link_pages.rs`) et les
//! groupes d'ordinateurs ([`station_groups`], onglet « Ordinateurs » de
//! `web/org_pages.rs`).
//!
//! Migration 9 : les réglages synchronisés ([`settings`], `GET /v1/settings`,
//! `PUT /v1/settings/<station>`) ; déplacer un ordinateur ([`moves`],
//! `web/move_pages.rs`).
//!
//! Tout ici est synchrone : le relais appelle [`Accounts::handle`] hors de
//! l'exécuteur (`spawn_blocking`), quelques requêtes à la fois ([`Accounts::gate`]),
//! parce qu'Argon2 prend du temps et de la mémoire exprès.

pub mod devices;
pub mod links;
pub mod mail;
pub mod orgs;
pub mod moves;
pub mod pages;
pub mod people;
pub mod password;
pub mod reach;
pub mod screens;
pub mod settings;
pub mod sso;
pub mod station_groups;
pub mod stations;
pub mod store;
pub mod totp;
mod watch;
pub mod web;

use std::net::IpAddr;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::{aead, digest, hmac, rand::SecureRandom};

use crate::config::AccountsConfig;
use crate::limits::Buckets;
use mail::Mailer;
use password::Hasher;
use store::Store;

/// Des octets aléatoires (le générateur du système).
pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    ring::rand::SystemRandom::new().fill(&mut out).expect("générateur aléatoire du système");
    out
}

/// Comparaison en temps constant.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn unb64(s: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(s).ok()
}

/// L'empreinte gardée d'un jeton.
pub fn token_hash(token: &str) -> Vec<u8> {
    digest::digest(&digest::SHA256, token.as_bytes()).as_ref().to_vec()
}

/// Un jeton de 256 bits et son empreinte.
pub fn new_token() -> (String, Vec<u8>) {
    let token = b64(&random::<32>());
    let hash = token_hash(&token);
    (token, hash)
}

/// Un code à six chiffres.
pub fn new_code() -> String {
    let n = u32::from_be_bytes(random::<4>()) % 1_000_000;
    format!("{n:06}")
}

/// Une adresse e-mail en minuscules, sans espaces autour ; `None` si elle n'en a pas l'air.
pub fn normalize_email(input: &str) -> Option<String> {
    let email = input.trim().to_lowercase();
    let (local, domain) = email.split_once('@')?;
    let ok = !local.is_empty()
        && local.len() <= 64
        && email.len() <= 254
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
        && !email.contains(|c: char| c.is_whitespace() || c.is_control() || "<>()[],;:\"\\".contains(c))
        && domain.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')
        && !local.contains('@');
    ok.then_some(email)
}

/// Les clés tirées du fichier `secret_key`.
pub struct Keys {
    totp: aead::LessSafeKey,
    mac: hmac::Key,
    /// L'empreinte des secrets courts gardés en base (codes de secours, codes e-mail : REL-22).
    secrets: hmac::Key,
}

impl Keys {
    pub fn new(secret: &[u8]) -> Keys {
        let derive = |label: &[u8]| hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, secret), label);
        let totp = aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_256_GCM, derive(b"kybernow comptes totp v1").as_ref()).expect("clé AES"));
        let mac = hmac::Key::new(hmac::HMAC_SHA256, derive(b"kybernow comptes cookies v1").as_ref());
        let secrets = hmac::Key::new(hmac::HMAC_SHA256, derive(b"kybernow comptes secrets v1").as_ref());
        Keys { totp, mac, secrets }
    }

    /// Lit la clé (au moins 32 caractères), ou la crée (64 chiffres hexadécimaux, réservée au relais).
    pub fn load_or_create(path: &Path) -> Result<Keys> {
        if !path.exists() {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).with_context(|| format!("dossier de la clé {}", dir.display()))?;
            }
            let hex: String = random::<32>().iter().map(|b| format!("{b:02x}")).collect();
            if store::create_whole(path, format!("{hex}\n").as_bytes()).with_context(|| format!("clé des comptes {}", path.display()))? {
                tracing::info!(fichier = %path.display(), "clé des comptes créée");
            }
        }
        let text = std::fs::read(path).with_context(|| format!("clé des comptes {}", path.display()))?;
        let secret = text.trim_ascii();
        anyhow::ensure!(secret.len() >= 32, "clé des comptes {} : 32 caractères au moins", path.display());
        Ok(Keys::new(secret))
    }

    /// Chiffre un secret TOTP, lié au compte : `nonce || chiffré`.
    pub fn seal(&self, account: i64, plain: &[u8]) -> Vec<u8> {
        let nonce = random::<12>();
        let mut buf = plain.to_vec();
        self.totp
            .seal_in_place_append_tag(aead::Nonce::assume_unique_for_key(nonce), aead::Aad::from(account.to_be_bytes()), &mut buf)
            .expect("chiffrement");
        let mut out = nonce.to_vec();
        out.extend_from_slice(&buf);
        out
    }

    pub fn open(&self, account: i64, sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < 12 + 16 {
            return None;
        }
        let (nonce, rest) = sealed.split_at(12);
        let nonce = aead::Nonce::try_assume_unique_for_key(nonce).ok()?;
        let mut buf = rest.to_vec();
        let plain = self.totp.open_in_place(nonce, aead::Aad::from(account.to_be_bytes()), &mut buf).ok()?;
        Some(plain.to_vec())
    }

    /// L'empreinte d'un secret court d'un compte (`usage` : `secours`, `verify`…), avec la clé du
    /// relais : une base qui fuit sans sa clé ne se retrouve pas en force brute (REL-22).
    pub fn secret_mac(&self, usage: &str, account: i64, secret: &str) -> Vec<u8> {
        hmac::sign(&self.secrets, format!("{usage}:{account}:{secret}").as_bytes()).as_ref().to_vec()
    }

    /// Signature (HMAC-SHA256) d'une valeur de cookie ou d'un jeton CSRF.
    pub fn sign(&self, data: &[u8]) -> String {
        b64(hmac::sign(&self.mac, data).as_ref())
    }

    pub fn check(&self, data: &[u8], signature: &str) -> bool {
        ct_eq(self.sign(data).as_bytes(), signature.as_bytes())
    }
}

/// La clé de limite d'une adresse : l'adresse en IPv4, son /64 en IPv6.
pub fn ip_key(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

const WINDOW: Duration = Duration::from_secs(15 * 60);

/// Les limites d'essais (docs/comptes.md, « Sécurité ») : 10 connexions par
/// adresse et 5 par compte en 15 minutes ; de même pour les codes ; le mot de
/// passe oublié et l'inscription par adresse ; trois e-mails par quart d'heure
/// vers une même adresse. Un essai réussi est rendu : seuls les échecs comptent.
pub struct Limiter {
    sign_in_ip: Buckets<IpAddr>,
    /// Par compte et par réseau (/24, /48) : un tiers ne bloque pas le titulaire depuis ailleurs (REL-08).
    sign_in_account_net: Buckets<(String, IpAddr)>,
    /// Par compte, tous réseaux : un plafond plus haut contre les essais répartis.
    sign_in_account: Buckets<String>,
    code_ip: Buckets<IpAddr>,
    code_account: Buckets<String>,
    forgot_ip: Buckets<IpAddr>,
    /// Les écrans ouverts dans un navigateur, par compte et par réseau : ailleurs, le compte continue.
    screen_account_net: Buckets<(i64, IpAddr)>,
    sign_up_ip: Buckets<IpAddr>,
    mail_to: Buckets<String>,
    invites_hour: Buckets<i64>,
    invites_day: Buckets<i64>,
    /// L'avis « Admin ouvert à distance » : une fois par heure par (ordinateur, destinataire, compte) (REL-40).
    admin_notice: Buckets<String>,
}

/// Les essais de mot de passe d'un compte en 15 minutes, tous réseaux confondus (REL-08).
pub const SIGN_IN_ACCOUNT_ALL: u32 = 30;

/// Les écrans qu'un compte ouvre dans un navigateur, depuis un même réseau, en 15 minutes.
pub const SCREENS: u32 = 10;

/// Les invitations et ajouts qu'un compte envoie (REL-13) : par heure, et par jour.
pub const INVITES_PER_HOUR: u32 = 20;
pub const INVITES_PER_DAY: u32 = 100;
/// Les familles et équipes qu'un compte peut créer.
pub const MAX_OWNED_ORGS: usize = 20;

/// Une limite atteinte : réessayer dans ce temps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limited(pub Duration);

impl Default for Limiter {
    fn default() -> Self {
        Limiter {
            sign_in_ip: Buckets::new(10, WINDOW),
            sign_in_account_net: Buckets::new(5, WINDOW),
            sign_in_account: Buckets::new(SIGN_IN_ACCOUNT_ALL, WINDOW),
            code_ip: Buckets::new(10, WINDOW),
            code_account: Buckets::new(5, WINDOW),
            forgot_ip: Buckets::new(10, WINDOW),
            screen_account_net: Buckets::new(SCREENS, WINDOW),
            sign_up_ip: Buckets::new(10, Duration::from_secs(3600)),
            mail_to: Buckets::new(3, WINDOW),
            invites_hour: Buckets::new(INVITES_PER_HOUR, Duration::from_secs(3600)),
            invites_day: Buckets::new(INVITES_PER_DAY, Duration::from_secs(86_400)),
            admin_notice: Buckets::new(1, Duration::from_secs(3600)),
        }
    }
}

impl Limiter {
    /// Un essai de mot de passe. `trusted` : ce navigateur présente un cookie de confiance de ce
    /// compte (REL-08) ; il ne compte alors que par adresse, pas pour le compte.
    pub fn sign_in(&mut self, ip: IpAddr, account: &str, trusted: bool) -> Result<(), Limited> {
        let now = Instant::now();
        self.sign_in_ip.take(&ip_key(ip), now).map_err(Limited)?;
        if trusted {
            return Ok(());
        }
        let net = (account.to_string(), crate::limits::subnet(ip));
        self.sign_in_account_net.take(&net, now).map_err(Limited)?;
        self.sign_in_account.take(&account.to_string(), now).map_err(|wait| {
            self.sign_in_account_net.refund(&net, now);
            Limited(wait)
        })
    }

    pub fn code(&mut self, ip: IpAddr, account: &str) -> Result<(), Limited> {
        let now = Instant::now();
        self.code_ip.take(&ip_key(ip), now).map_err(Limited)?;
        self.code_account.take(&account.to_string(), now).map_err(Limited)
    }

    /// Une connexion réussie ne compte pas dans les essais.
    pub fn sign_in_ok(&mut self, ip: IpAddr, account: &str) {
        let now = Instant::now();
        self.sign_in_ip.refund(&ip_key(ip), now);
        self.sign_in_account_net.refund(&(account.to_string(), crate::limits::subnet(ip)), now);
        self.sign_in_account.refund(&account.to_string(), now);
    }

    /// Un code accepté ne compte pas dans les essais.
    pub fn code_ok(&mut self, ip: IpAddr, account: &str) {
        let now = Instant::now();
        self.code_ip.refund(&ip_key(ip), now);
        self.code_account.refund(&account.to_string(), now);
    }

    pub fn forgot(&mut self, ip: IpAddr) -> Result<(), Limited> {
        self.forgot_ip.take(&ip_key(ip), Instant::now()).map_err(Limited)
    }

    pub fn sign_up(&mut self, ip: IpAddr) -> Result<(), Limited> {
        self.sign_up_ip.take(&ip_key(ip), Instant::now()).map_err(Limited)
    }

    /// Un écran de plus ouvert par ce compte depuis ce réseau ? `count` : il s'ouvre ; sinon, la question seule.
    pub fn screen(&mut self, ip: IpAddr, account: i64, count: bool) -> Result<(), Limited> {
        let (key, now) = ((account, crate::limits::subnet(ip)), Instant::now());
        self.screen_account_net.take(&key, now).map_err(Limited)?;
        if !count {
            self.screen_account_net.refund(&key, now);
        }
        Ok(())
    }

    /// Une invitation (ou un ajout) de plus envoyée par ce compte ?
    pub fn invite(&mut self, account: i64) -> Result<(), Limited> {
        let now = Instant::now();
        self.invites_day.take(&account, now).map_err(Limited)?;
        self.invites_hour.take(&account, now).map_err(|wait| {
            self.invites_day.refund(&account, now);
            Limited(wait)
        })
    }

    /// Un avis « Admin ouvert » de plus pour cette clé ?
    pub fn admin_notice(&mut self, key: &str) -> bool {
        self.admin_notice.take(&key.to_string(), Instant::now()).is_ok()
    }

    /// Un e-mail de plus vers cette adresse ?
    pub fn mail(&mut self, to: &str) -> bool {
        self.mail_to.take(&to.to_string(), Instant::now()).is_ok()
    }

    fn sweep(&mut self) {
        let now = Instant::now();
        self.sign_in_ip.sweep(now);
        self.sign_in_account_net.sweep(now);
        self.sign_in_account.sweep(now);
        self.code_ip.sweep(now);
        self.code_account.sweep(now);
        self.forgot_ip.sweep(now);
        self.screen_account_net.sweep(now);
        self.sign_up_ip.sweep(now);
        self.mail_to.sweep(now);
        self.invites_hour.sweep(now);
        self.invites_day.sweep(now);
        self.admin_notice.sweep(now);
    }
}

/// L'horloge des comptes (secondes Unix) ; les essais la remplacent.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub fn system_clock() -> Clock {
    Arc::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0))
}

/// Les requêtes de comptes servies en même temps (Argon2 : 19 Mio et quelques dizaines de millisecondes chacune).
pub const CONCURRENT: usize = 8;

/// Les comptes du relais.
pub struct Accounts {
    db: Mutex<Store>,
    pub keys: Keys,
    pub mailer: Option<Arc<dyn Mailer>>,
    /// L'adresse publique des pages (`https://share.kybernow.app`), pour les liens des e-mails.
    pub public_url: String,
    pub hasher: Hasher,
    pub limits: Mutex<Limiter>,
    clock: Clock,
    /// Quelques requêtes à la fois, hors de l'exécuteur.
    pub gate: tokio::sync::Semaphore,
    /// L'API des appareils, à part : pas d'Argon2, et `/v1/access` ouvre les sessions (REL-17).
    pub api_gate: tokio::sync::Semaphore,
    /// Lot 2 : la clé de signature, les codes de rattachement, le lien vers les Stations.
    pub stations: stations::Stations,
    /// Lot 3 : les limites des appareils.
    pub devices: devices::Devices,
    /// Les fournisseurs d'identité (SSO), aucun par défaut.
    pub sso: sso::Sso,
    /// « Appareils approuvés » du relais (`[access] approval`, `RELAY_APPROVAL`) : la page de
    /// consentement de l'appareil n'est alors qu'une confirmation, passée d'office sinon.
    pub approval_required: bool,
    /// Les comptes qui gèrent le relais (`[access] managers`, `RELAY_MANAGERS`) : « Votre relais ».
    pub managers: Vec<String>,
    /// Le dernier essai du SSO depuis `/gestion` : quand, et s'il a abouti (en mémoire).
    pub sso_tested: Mutex<Option<(i64, bool, usize)>>,
    /// Les identités qui attendent le code du compte pour s'y lier, par demi-session ; en mémoire.
    pub sso_waiting: Mutex<HashMap<i64, SsoWaiting>>,
    /// Les accès délivrés, à revoir quand un droit change.
    watch: watch::Watch,
    /// Les sessions d'écran que les Stations redemandent ; en mémoire.
    pub screens: screens::Screens,
}

/// Une identité vérifiée par son fournisseur, à lier à un compte une fois son code donné.
#[derive(Debug, Clone)]
pub struct SsoWaiting {
    pub account: i64,
    pub issuer: String,
    pub subject: String,
    /// Le jeton d'identité, pour la déconnexion chez le fournisseur.
    pub token: String,
    pub at: i64,
}

/// Pourquoi une identité d'un fournisseur n'ouvre pas de compte.
#[derive(Debug)]
pub enum SsoRefusal {
    /// Le fournisseur ne donne pas d'adresse lisible.
    NoEmail,
    /// L'adresse n'est pas d'un domaine du fournisseur (`strict`).
    Domain,
    /// Le fournisseur ne dit pas l'adresse vérifiée.
    Unverified,
    /// Un compte de cette adresse existe, protégé, et le fournisseur ne fait pas foi pour elle (sans
    /// `strict`) : il se lie après le code de son application (ce compte-là)…
    Code(i64),
    /// …ou depuis le compte ouvert avec sa passkey.
    Passkey,
    /// Son mot de passe a été refait par e-mail : sa passkey d'avant doit d'abord servir une fois.
    Awaited,
    Failed(anyhow::Error),
}

impl Accounts {
    /// Ouvre la base et la clé, démarre l'envoi des e-mails.
    pub fn open(cfg: &AccountsConfig, public_url: String) -> Result<Accounts> {
        let clock = system_clock();
        let store = Store::open(&cfg.database, clock())?;
        // Une base qui a des doubles authentifications sans sa clé (restaurée à part ?) : une
        // nouvelle clé les rendrait illisibles. On refuse de démarrer plutôt (REL-07).
        if !cfg.secret_key.exists() {
            let active = store.active_totp_count()?;
            anyhow::ensure!(
                active == 0,
                "clé des comptes {} absente, mais {active} compte(s) ont la double authentification : remettez la clé d'origine",
                cfg.secret_key.display()
            );
        }
        let keys = Keys::load_or_create(&cfg.secret_key)?;
        let mailer: Option<Arc<dyn Mailer>> = match &cfg.smtp {
            Some(smtp) => Some(Arc::new(mail::Smtp::start(smtp)?)),
            None => {
                tracing::info!("comptes sans SMTP : ni vérification par e-mail ni mot de passe oublié");
                None
            }
        };
        #[cfg(feature = "vitrine")]
        let mailer = mail::Folder::from_env().map(|f| Arc::new(f) as Arc<dyn Mailer>).or(mailer);
        let mut accounts = Accounts::with(store, keys, mailer, public_url, Hasher::new(), clock);
        let dir = cfg.secret_key.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        accounts.stations = stations::Stations::new(stations::SigningKeys::load_or_create(dir)?);
        accounts.sso = sso::Sso::open(&cfg.sso)?;
        if !accounts.sso.providers.is_empty() {
            tracing::info!(fournisseurs = ?accounts.sso.names(), "SSO : fournisseurs d'identité réglés");
        }
        Ok(accounts)
    }

    pub fn with(store: Store, keys: Keys, mailer: Option<Arc<dyn Mailer>>, public_url: String, hasher: Hasher, clock: Clock) -> Accounts {
        Accounts {
            db: Mutex::new(store),
            keys,
            mailer,
            public_url,
            hasher,
            limits: Mutex::new(Limiter::default()),
            clock,
            gate: tokio::sync::Semaphore::new(CONCURRENT),
            api_gate: tokio::sync::Semaphore::new(CONCURRENT),
            stations: stations::Stations::new(stations::SigningKeys::ephemeral()),
            devices: devices::Devices::default(),
            sso: sso::Sso::none(),
            approval_required: false,
            managers: Vec::new(),
            sso_tested: Mutex::new(None),
            sso_waiting: Mutex::new(HashMap::new()),
            watch: watch::Watch::default(),
            screens: screens::Screens::default(),
        }
    }

    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    pub fn db(&self) -> MutexGuard<'_, Store> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Le nom de ce relais dans les applications d'authentification : « KyberNow (share.kybernow.app) ».
    pub fn issuer(&self) -> String {
        let host = self.public_url.trim_start_matches("https://");
        format!("KyberNow ({host})")
    }

    /// `kybernow-relay accounts add` : un compte déjà vérifié, créé par l'administrateur du relais.
    pub fn add_verified(&self, email: &str, name: &str, password: &str) -> Result<i64> {
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        if let Err(weak) = password::check_new(password, &email) {
            anyhow::bail!("mot de passe refusé : {}", pages::weak_text(crate::pages::Lang::Fr, weak));
        }
        let hash = self.hasher.hash(password);
        let now = self.now();
        let db = self.db();
        // Tout ou rien : « compte non créé » veut dire qu'il ne l'est pas.
        store::atomic(&db.conn, || {
            let id = db.create_account(&email, name.trim(), &hash, "fr", Some(now), now)?.context("cette adresse a déjà un compte")?;
            // Lots 4 et 5 : les invitations qui attendaient cette adresse.
            db.claim_invitations(id, now)?;
            db.audit(Some(id), "compte_cree_par_l_administrateur", None, now)?;
            Ok(id)
        })
    }

    /// L'adresse du compte d'une session entière de navigateur (cookie `__Host-kn_session`) :
    /// pour la page `/gestion` d'un relais à appareils approuvés (`[access] managers`). Vrai avec elle :
    /// son mot de passe a été refait par e-mail et sa passkey d'avant est attendue, elle ne gère rien. Une
    /// session ouverte par le SSO vaut double authentification, ici comme pour les équipes : rien d'attendu.
    pub fn session_email(&self, token: &str) -> Option<(String, bool)> {
        let db = self.db();
        let s = db.session(&token_hash(token), self.now()).ok()??;
        let a = db.account(s.account).ok()??;
        let awaited = s.sso.is_none() && db.passkey_awaited(a.id).unwrap_or(true);
        (s.mfa_done && a.verified() && !a.suspended()).then_some((a.email, awaited))
    }

    /// Cette adresse gère le relais.
    pub fn manages_relay(&self, email: &str) -> bool {
        self.managers.iter().any(|m| m.eq_ignore_ascii_case(email))
    }

    /// Le compte d'une identité venue d'un fournisseur (SSO, docs/relais-prive-et-sso.md, 2) :
    /// déjà liée ; sinon l'adresse (vérifiée, et d'un domaine du fournisseur si `strict`) se lie
    /// au compte de même adresse, ou crée un compte vérifié sans mot de passe.
    pub fn sso_account(&self, provider: &sso::Provider, id: &sso::Identity, lang: &str) -> std::result::Result<i64, SsoRefusal> {
        let now = self.now();
        let db = self.db();
        if let Some(a) = db.external_account(&id.issuer, &id.subject).map_err(SsoRefusal::Failed)? {
            return Ok(a.id);
        }
        let email = normalize_email(&id.email).ok_or(SsoRefusal::NoEmail)?;
        if provider.cfg.strict && !provider.accepts(&email) {
            return Err(SsoRefusal::Domain);
        }
        // Entra ID : l'adresse de l'annuaire, seulement dans les domaines réglés (même sans
        // `strict` : l'administrateur d'un annuaire peut s'y donner n'importe quelle adresse).
        let in_domains = !provider.cfg.domains.is_empty() && provider.accepts(&email);
        let trusted = id.email_verified || (id.directory && in_domains);
        if !trusted {
            return Err(SsoRefusal::Unverified);
        }
        let account = match db.account_by_email(&email).map_err(SsoRefusal::Failed)? {
            Some(a) => {
                // Sans `strict`, n'importe quel fournisseur d'adresses vérifiées passe : l'adresse seule
                // n'ôte pas la protection du compte. Dans les domaines d'un fournisseur obligatoire (`only`),
                // il fait foi comme avec `strict` : c'est la seule entrée de ces comptes.
                if !provider.cfg.strict && !provider.forbids_password(&email) {
                    // D'abord : ce qu'il reste au compte, ou ce qui s'y est ajouté depuis, ne remplace pas la
                    // passkey attendue.
                    if db.passkey_awaited(a.id).map_err(SsoRefusal::Failed)? {
                        return Err(SsoRefusal::Awaited);
                    }
                    if db.has_codes(a.id).map_err(SsoRefusal::Failed)? {
                        return Err(SsoRefusal::Code(a.id));
                    }
                    if !db.passkeys(a.id).map_err(SsoRefusal::Failed)?.is_empty() {
                        return Err(SsoRefusal::Passkey);
                    }
                }
                if !a.verified() {
                    db.set_verified(a.id, now).map_err(SsoRefusal::Failed)?;
                }
                db.audit(Some(a.id), "sso_lie", None, now).map_err(SsoRefusal::Failed)?;
                a.id
            }
            None => {
                let name = stations::without_address(&id.name);
                let name = if name.is_empty() { email.split('@').next().unwrap_or_default().to_string() } else { name };
                // Pas de mot de passe : une empreinte qui ne se lit pas ne laisse entrer personne.
                let id = db.create_account(&email, &name, "!sso", lang, Some(now), now).map_err(SsoRefusal::Failed)?.ok_or(SsoRefusal::NoEmail)?;
                db.claim_invitations(id, now).map_err(SsoRefusal::Failed)?;
                db.audit(Some(id), "compte_cree_par_sso", None, now).map_err(SsoRefusal::Failed)?;
                id
            }
        };
        db.link_external(&id.issuer, &id.subject, account, now).map_err(SsoRefusal::Failed)?;
        Ok(account)
    }

    /// Crée, ou remet à neuf, un compte de démonstration pour l'App Review (docs/comptes.md, « Compte de
    /// démonstration ») : adresse vérifiée, ce mot de passe, sans double authentification ni passkey,
    /// marqué « démo » (il ne peut pas en ajouter), avec le seul droit Session, sans échéance, sur la
    /// Station donnée (identifiant ou nom). Donne le nom de la Station.
    pub fn make_demo(&self, email: &str, name: &str, password: &str, station: &str) -> Result<String> {
        use kybernow_tunnel::access::{Right, Rights};
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        if let Err(weak) = password::check_new(password, &email) {
            anyhow::bail!("mot de passe refusé : {}", pages::weak_text(crate::pages::Lang::Fr, weak));
        }
        let hash = self.hasher.hash(password);
        let now = self.now();
        let db = self.db();
        let st = match db.station(station)? {
            Some(st) => st,
            None => {
                let mut found = db.stations_named(station)?;
                match found.len() {
                    0 => anyhow::bail!("aucun ordinateur rattaché ne s'appelle « {station} » (ni n'a cet identifiant)"),
                    1 => found.remove(0),
                    n => anyhow::bail!("{n} ordinateurs s'appellent « {station} » : donnez son identifiant"),
                }
            }
        };
        let Some(owner) = st.account else {
            anyhow::bail!("« {} » appartient à une famille ou une équipe : rattachez la Station de démonstration à une personne", st.name);
        };
        let id = match db.account_by_email(&email)? {
            Some(a) => {
                anyhow::ensure!(a.id != owner, "ce compte est le propriétaire de « {} » : prenez une autre adresse", st.name);
                db.set_password(a.id, &hash)?;
                db.set_verified(a.id, now)?;
                a.id
            }
            None => {
                let name = if name.trim().is_empty() { "App Review" } else { name.trim() };
                let id = db.create_account(&email, name, &hash, "en", Some(now), now)?.context("cette adresse a déjà un compte")?;
                db.claim_invitations(id, now)?;
                id
            }
        };
        // Remis à neuf : ce qu'un testeur a pu ajouter avant le marquage part, ses sessions aussi.
        db.delete_totp(id)?;
        db.delete_passkeys_since(id, i64::MIN)?;
        db.delete_sessions(id, None)?;
        db.set_demo(id, true)?;
        db.grant_person(&st.id, id, &Rights::new([Right::Session]), None, owner, now)?;
        db.audit(Some(id), "compte_demo", None, now)?;
        Ok(st.name)
    }

    /// Efface un compte et tout ce qui lui appartient (« Supprimer le compte », ou le gestionnaire du
    /// relais) : ses Stations, et celles d'une famille ou d'une équipe effacée avec lui, sont prévenues ;
    /// une Station éteinte l'apprend à sa prochaine connexion ([`Accounts::attach_status`]). L'e-mail
    /// « Compte supprimé » part. Faux s'il n'existait plus.
    pub fn erase_account(&self, account: &store::Account) -> Result<bool> {
        let Some(stations) = self.db().delete_account(account.id)? else { return Ok(false) };
        for station in &stations {
            self.stations.send(station, kybernow_tunnel::msg::Msg::Detached { req: None });
        }
        if let Some(mailer) = &self.mailer {
            let lang = if account.lang == "en" { crate::pages::Lang::En } else { crate::pages::Lang::Fr };
            mailer.send(mail::compose(&self.public_url, &account.email, &account.name, lang, mail::Message::AccountDeleted));
        }
        Ok(true)
    }

    /// Suspend ou reprend un compte, par son adresse (`/gestion`, `kybernow-relay comptes`).
    /// Suspendu : sessions web et d'appareil fermées, connexion refusée ; ordinateurs et droits gardés.
    pub fn suspend(&self, email: &str, suspended: bool) -> Result<bool> {
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        let now = self.now();
        let db = self.db();
        let account = db.account_by_email(&email)?.context("aucun compte à cette adresse")?;
        let changed = db.set_suspended(account.id, suspended, now)?;
        if changed {
            db.audit(Some(account.id), if suspended { "compte_suspendu" } else { "compte_repris" }, None, now)?;
        }
        Ok(changed)
    }

    /// Le gestionnaire retire l'application de codes d'un compte, avec ses codes de secours et ses
    /// navigateurs de confiance (`/gestion`) : la personne ne la reconnaît pas, ou l'a perdue. Elle
    /// reçoit un e-mail. Faux si le compte n'en a pas.
    pub fn remove_codes(&self, email: &str) -> Result<bool> {
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        let now = self.now();
        let account = {
            let db = self.db();
            let account = db.account_by_email(&email)?.context("aucun compte à cette adresse")?;
            if !db.has_codes(account.id)? {
                return Ok(false);
            }
            db.delete_totp(account.id)?;
            db.audit(Some(account.id), "double_authentification_retiree_par_le_gestionnaire", None, now)?;
            account
        };
        if let Some(mailer) = &self.mailer {
            let lang = if account.lang == "en" { crate::pages::Lang::En } else { crate::pages::Lang::Fr };
            let link = |path: &str| format!("{}{path}?lang={}", self.public_url, lang.code());
            let (when, account_link, forgot) = (mail::moment(lang, now), link("/compte"), link("/compte/oubli"));
            mailer.send(mail::compose(&self.public_url, &account.email, &account.name, lang, mail::Message::CodesRemoved { when: &when, account: &account_link, forgot: &forgot }));
        }
        Ok(true)
    }

    /// Le gestionnaire a vérifié qui est la personne : elle gère de nouveau ses équipes sans sa passkey
    /// d'avant, perdue (`/gestion`, `kybernow-relay comptes verifier`). Elle reçoit un e-mail si le relais
    /// en envoie. Faux si rien n'était attendu.
    pub fn accept_person(&self, email: &str) -> Result<bool> {
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        let now = self.now();
        let account = {
            let db = self.db();
            let account = db.account_by_email(&email)?.context("aucun compte à cette adresse")?;
            if !db.stop_awaiting_passkey(account.id)? {
                return Ok(false);
            }
            db.audit(Some(account.id), "personne_verifiee_par_le_gestionnaire", None, now)?;
            account
        };
        if let Some(mailer) = &self.mailer {
            let lang = if account.lang == "en" { crate::pages::Lang::En } else { crate::pages::Lang::Fr };
            let link = |path: &str| format!("{}{path}?lang={}", self.public_url, lang.code());
            let (when, account_link, forgot) = (mail::moment(lang, now), link("/compte"), link("/compte/oubli"));
            mailer.send(mail::compose(&self.public_url, &account.email, &account.name, lang, mail::Message::PersonAccepted { when: &when, account: &account_link, forgot: &forgot }));
        }
        Ok(true)
    }

    /// Supprime un compte par son adresse (`/gestion`, `kybernow-relay comptes supprimer`).
    pub fn erase_by_email(&self, email: &str) -> Result<()> {
        let email = normalize_email(email).context("adresse e-mail invalide")?;
        let account = self.db().account_by_email(&email)?.context("aucun compte à cette adresse")?;
        anyhow::ensure!(self.erase_account(&account)?, "aucun compte à cette adresse");
        tracing::info!("compte supprimé par le gestionnaire du relais");
        Ok(())
    }

    /// Le ménage, toutes les 30 secondes : limites revenues au calme, jetons et sessions expirés,
    /// comptes jamais vérifiés depuis sept jours.
    pub fn sweep(&self) {
        self.limits.lock().unwrap_or_else(|e| e.into_inner()).sweep();
        let now = self.now();
        self.sso_waiting.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, w| now - w.at < web::HALF_SESSION_SECS);
        if let Err(e) = self.db().sweep(self.now()) {
            tracing::warn!("ménage de la base des comptes : {e:#}");
        }
        self.sweep_devices();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_e_mail() {
        assert_eq!(normalize_email("  Ana.Martin@Exemple.ORG "), Some("ana.martin@exemple.org".into()));
        assert_eq!(normalize_email("a+tag@b.co"), Some("a+tag@b.co".into()));
        for bad in ["", "a", "a@b", "@b.org", "a@.org", "a@b..org", "a b@c.org", "a@b@c.org", "<a@b.org>", "a@b.org.", "a@b_c.org"] {
            assert_eq!(normalize_email(bad), None, "{bad}");
        }
    }

    #[test]
    fn secrets_chiffres_et_lies_au_compte() {
        let keys = Keys::new(&[7u8; 32]);
        let sealed = keys.seal(1, b"secret totp");
        assert_ne!(&sealed[12..sealed.len() - 16], b"secret totp");
        assert_eq!(keys.open(1, &sealed).as_deref(), Some(&b"secret totp"[..]));
        assert_eq!(keys.open(2, &sealed), None, "lié au compte");
        assert_eq!(Keys::new(&[8u8; 32]).open(1, &sealed), None, "autre clé");
        assert_ne!(keys.seal(1, b"x"), keys.seal(1, b"x"), "nonce aléatoire");
        let sig = keys.sign(b"cookie");
        assert!(keys.check(b"cookie", &sig) && !keys.check(b"cookie2", &sig));
    }

    #[test]
    fn pas_de_nouvelle_cle_sous_des_doubles_authentifications() {
        // REL-07 : la base a un TOTP activé, la clé manque : le relais refuse de démarrer.
        let dir = std::env::temp_dir().join(format!("kn-cle-totp-{}", kybernow_tunnel::id::random_id()));
        let cfg = crate::config::AccountsConfig { enabled: true, database: dir.join("accounts.db"), secret_key: dir.join("secret.key"), public_url: None, smtp: None, sso: Vec::new() };
        {
            let store = Store::open(&cfg.database, 100).unwrap();
            let id = store.create_account("a@exemple.org", "A", "h", "fr", Some(0), 100).unwrap().unwrap();
            store.set_pending_totp(id, b"chiffre").unwrap();
            store.activate_totp(id, 0, 100).unwrap();
        }
        let err = Accounts::open(&cfg, "https://share.test".into()).err().expect("refusé");
        assert!(format!("{err:#}").contains("remettez la clé"), "{err:#}");
        assert!(!cfg.secret_key.exists(), "aucune clé créée");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cle_creee_au_premier_demarrage() {
        let dir = std::env::temp_dir().join(format!("kn-cle-{}", kybernow_tunnel::id::random_id()));
        let path = dir.join("secret.key");
        let a = Keys::load_or_create(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.trim().len(), 64);
        let b = Keys::load_or_create(&path).unwrap();
        assert_eq!(a.sign(b"x"), b.sign(b"x"), "relue, pas recréée");
        std::fs::write(&path, "court").unwrap();
        assert!(Keys::load_or_create(&path).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn jetons_et_codes() {
        let (token, hash) = new_token();
        assert_eq!(token.len(), 43, "256 bits en base64url");
        assert_eq!(hash, token_hash(&token));
        assert_eq!(hash.len(), 32);
        let code = new_code();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));
        assert_eq!(ip_key("2001:db8:1:2:3:4:5:6".parse().unwrap()), "2001:db8:1:2::".parse::<IpAddr>().unwrap());
        assert_eq!(ip_key("::ffff:192.0.2.1".parse().unwrap()), "192.0.2.1".parse::<IpAddr>().unwrap());
    }
}
