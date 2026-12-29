//! Réglages du relais : un fichier TOML facultatif (`/config/relay.toml`),
//! puis les variables d'environnement `KN_RELAY_*`, qui passent avant.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Le nom du relais ; les Stations sont servies sous `<id>.<domain>`.
    pub domain: String,
    /// Adresse d'écoute, en TCP et en UDP sur le même port.
    pub listen: SocketAddr,
    /// Port public annoncé, si la box en publie un autre que le port
    /// d'écoute : liens (`/j/{code}`) et origines des Stations
    /// (`https://<id>.<domaine>`, sans port au 443).
    pub public_port: Option<u16>,
    /// La zone dont le relais fait passer le TLS jusqu'aux Stations, sans le
    /// déchiffrer : le navigateur ouvre une Station par `<id>.<tls_zone>`
    /// (docs/relais.md, « Navigateur chiffré de bout en bout »). Absente :
    /// `station.<domain>` ; vide : passage coupé. Seulement au port public 443.
    pub tls_zone: Option<String>,
    /// Certificat (chaîne complète, PEM) et clé de `<domain>` et `*.<domain>`.
    pub cert: PathBuf,
    pub key: PathBuf,
    /// Liste de bannissement (une adresse ou un réseau par ligne), relue à chaud.
    pub banlist: Option<PathBuf>,
    /// Avertit dans le journal au-delà de ce débit sortant (0 : jamais).
    pub egress_alert_mbps: u64,
    /// Plafond global des paquets relayés (0 : aucun plafond).
    pub global_cap_mbps: u64,
    pub metrics: MetricsConfig,
    pub limits: Limits,
    pub accounts: AccountsConfig,
    /// Appareils approuvés (docs/relais-prive-et-sso.md, 3), coupés par défaut.
    pub access: AccessConfig,
}

/// Un relais privé : chaque app et chaque Station attend l'accord du gestionnaire.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccessConfig {
    pub approval: bool,
    /// Les décisions (SQLite, dans le volume en écriture, avec la base des comptes).
    pub database: PathBuf,
    /// Le mot de passe de la page `/gestion`, seul sur une ligne (absent : pas de connexion par
    /// mot de passe ; la ligne de commande marche toujours).
    pub password_file: Option<PathBuf>,
    /// Avec les comptes : les adresses des comptes qui gèrent les appareils, sans mot de passe à part.
    pub managers: Vec<String>,
}

impl Default for AccessConfig {
    fn default() -> Self {
        AccessConfig { approval: false, database: PathBuf::from("/data/appareils.db"), password_file: None, managers: Vec::new() }
    }
}

/// Les comptes KyberNow (docs/comptes.md, « Réglages »), coupés par défaut.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AccountsConfig {
    pub enabled: bool,
    /// La base SQLite (dans un volume en écriture).
    pub database: PathBuf,
    /// Le fichier de la clé secrète (chiffrement des secrets TOTP, signature
    /// des cookies) : créé au premier démarrage s'il n'existe pas.
    pub secret_key: PathBuf,
    /// L'adresse publique des pages, pour les liens des e-mails
    /// (`https://<domaine>[:port public]` par défaut).
    pub public_url: Option<String>,
    /// L'envoi des e-mails ; sans lui, ni vérification ni mot de passe
    /// oublié, et l'administrateur du relais crée les comptes.
    pub smtp: Option<SmtpConfig>,
    /// Les fournisseurs d'identité (SSO OIDC, docs/relais-prive-et-sso.md, 2) :
    /// « Se connecter avec {name} » sur les pages de connexion.
    pub sso: Vec<SsoConfig>,
}

impl Default for AccountsConfig {
    fn default() -> Self {
        AccountsConfig {
            enabled: false,
            database: PathBuf::from("/data/accounts.db"),
            secret_key: PathBuf::from("/data/secret.key"),
            public_url: None,
            smtp: None,
            sso: Vec::new(),
        }
    }
}

/// Un fournisseur d'identité OpenID Connect (Entra ID, Google Workspace,
/// Keycloak, Authentik…), `[[accounts.sso]]`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SsoConfig {
    /// Le nom du bouton : « Se connecter avec {name} ».
    pub name: String,
    /// L'émetteur (`https://login.microsoftonline.com/<locataire>/v2.0`) : sa
    /// découverte est `<issuer>/.well-known/openid-configuration`.
    pub issuer: String,
    pub client_id: String,
    /// Le secret du client, dans un fichier à part (un secret Docker).
    pub client_secret_file: PathBuf,
    /// Les domaines des adresses acceptées (`leslignes.fr`) ; vide : toutes.
    #[serde(default)]
    pub domains: Vec<String>,
    /// Vrai : les adresses de ces domaines n'ont plus de mot de passe.
    #[serde(default)]
    pub only: bool,
    /// Vrai (défaut) : seules les adresses de `domains` sont acceptées à la
    /// connexion ; faux : toutes les adresses vérifiées par le fournisseur.
    #[serde(default = "default_true")]
    pub strict: bool,
}

/// Le serveur SMTP des e-mails des comptes.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SmtpConfig {
    pub host: String,
    #[serde(default = "default_smtp_port")]
    pub port: u16,
    /// STARTTLS (port 587) ; `false` : TLS dès la connexion (port 465).
    #[serde(default = "default_true")]
    pub starttls: bool,
    pub user: Option<String>,
    /// Le mot de passe, dans un fichier à part (un secret Docker).
    pub password_file: Option<PathBuf>,
    /// L'expéditeur : `KyberNow <comptes@exemple.org>`.
    pub from: String,
}

fn default_smtp_port() -> u16 {
    587
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MetricsConfig {
    /// Métriques Prometheus et `/healthz` (`None` : coupées).
    pub listen: Option<SocketAddr>,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        MetricsConfig { listen: Some("127.0.0.1:9464".parse().expect("adresse")) }
    }
}

/// Les limites (docs/relais.md, « Limites et protections du relais »).
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub lookups_per_minute: u32,
    pub lookups_per_hour: u32,
    pub lookups_per_minute_subnet: u32,
    pub lookups_per_minute_total: u32,
    pub quic_per_ip: usize,
    pub quic_handshakes_per_minute_per_ip: u32,
    pub quic_total: usize,
    /// Au-delà de ce nombre de négociations par seconde, preuve d'adresse (Retry).
    pub retry_above_per_second: u32,
    pub tcp_per_ip: usize,
    /// Connexions TCP (repli et pages) en tout (REL-16).
    pub tcp_total: usize,
    pub stations_per_ip: usize,
    /// Connexions de Station acceptées par minute et par adresse (une
    /// Station se reconnecte rarement ; sans cette limite, des clés jetables
    /// en rafale garderaient des codes 120 s chacune).
    pub stations_per_minute_per_ip: u32,
    pub clients_per_station: usize,
    /// Clients d'une même Station depuis une même adresse (un /64 en IPv6).
    pub clients_per_station_per_ip: usize,
    /// Un client d'une Station sans flux ni connexion relayée pendant ce
    /// temps est renvoyé : sa place se libère.
    pub client_idle_secs: u64,
    pub flows_per_client: usize,
    pub codes_per_station: usize,
    pub header_timeout_secs: u64,
    pub max_header_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            lookups_per_minute: 10,
            lookups_per_hour: 60,
            lookups_per_minute_subnet: 30,
            lookups_per_minute_total: 600,
            quic_per_ip: 16,
            quic_handshakes_per_minute_per_ip: 60,
            quic_total: 4096,
            retry_above_per_second: 100,
            tcp_per_ip: 32,
            tcp_total: 4096,
            stations_per_ip: 4,
            stations_per_minute_per_ip: 20,
            clients_per_station: 8,
            clients_per_station_per_ip: 2,
            client_idle_secs: 30,
            flows_per_client: 4,
            codes_per_station: 4,
            header_timeout_secs: 10,
            max_header_bytes: 16 * 1024,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        let domain = "share.kybernow.app".to_string();
        Config {
            cert: PathBuf::from(format!("/certs/certificates/{domain}.crt")),
            key: PathBuf::from(format!("/certs/certificates/{domain}.key")),
            domain,
            listen: "0.0.0.0:8443".parse().expect("adresse"),
            public_port: None,
            tls_zone: None,
            banlist: None,
            egress_alert_mbps: 0,
            global_cap_mbps: 0,
            metrics: MetricsConfig::default(),
            limits: Limits::default(),
            accounts: AccountsConfig::default(),
            access: AccessConfig::default(),
        }
    }
}

/// Révision du `docker-compose.yml` du dépôt, qu'il passe au relais par `KN_RELAY_COMPOSE` : augmentée
/// à chaque changement publié du compose. 2 : SSO_*, RELAY_APPROVAL et RELAY_MANAGERS (0.12.0).
/// 3 : la mise à jour de la nuit reprend aussi le compose (dossier en écriture pour `updater`).
/// 4 : SSO_STRICT (0.12.4). 5 : RELAY_LOG_DAYS, les journaux gardés 30 jours au plus (0.90).
///
/// Depuis la révision 3, l'image porte le compose, `update.sh` et `lego.sh` (`/usr/share/kybernow-relay`,
/// avec `compose.sha256`) : la mise à jour de la nuit remplace ceux qui n'ont jamais été retouchés.
/// Un compose plus ancien que l'image veut donc dire : d'avant la révision 3 (son `updater` voit le
/// dossier en lecture seule et ne peut pas se remplacer lui-même : une commande à taper une fois),
/// ou retouché à la main (la mise à jour le laisse, son journal le dit).
pub const COMPOSE_REVISION: u32 = 5;

/// La commande à taper une fois, depuis le dossier du relais, pour passer à un compose qui se met à jour.
pub const COMPOSE_ONCE: &str = "docker compose cp relay:/usr/share/kybernow-relay/update.sh /tmp/kybernow-update.sh && sh /tmp/kybernow-update.sh compose";

/// L'avertissement d'un compose plus ancien que l'image : `None` hors de Docker Compose (pas de
/// `KN_RELAY_DOMAIN`, que tout compose du dépôt passe) ou avec un compose à jour.
pub fn stale_compose(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    get("KN_RELAY_DOMAIN").filter(|d| !d.trim().is_empty())?;
    let revision = get("KN_RELAY_COMPOSE").and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(1);
    (revision < COMPOSE_REVISION).then(|| {
        let why = if revision < 3 {
            format!("son service updater ne peut pas le reprendre tout seul : une fois, depuis le dossier du relais, {COMPOSE_ONCE}")
        } else {
            "la mise à jour de la nuit le laisse quand il a été retouché à la main (docker compose logs updater) : \
             reportez vos changements dans le nouveau (docker compose cp relay:/usr/share/kybernow-relay/docker-compose.yml \
             docker-compose.yml.nouveau), puis docker compose up -d"
                .to_string()
        };
        format!(
            "docker-compose.yml plus ancien que le relais (révision {revision}, attendue {COMPOSE_REVISION}) : des réglages de .env \
             peuvent ne pas arriver au relais ; {why} (README.md, « Mettre à jour »)"
        )
    })
}

impl Config {
    /// Le fichier (s'il existe), puis l'environnement.
    pub fn load(path: Option<&Path>) -> Result<Config> {
        let mut cfg = match path {
            Some(p) if p.exists() => {
                let text = std::fs::read_to_string(p).with_context(|| format!("lecture de {}", p.display()))?;
                toml::from_str(&text).with_context(|| format!("{} illisible", p.display()))?
            }
            _ => Config::default(),
        };
        cfg.apply_env(|k| std::env::var(k).ok())?;
        cfg.check()?;
        Ok(cfg)
    }

    /// `KN_RELAY_DOMAIN`, `KN_RELAY_LISTEN`, `KN_RELAY_PUBLIC_PORT`, `KN_RELAY_TLS_ZONE` (une zone, ou `off`),
    /// `KN_RELAY_CERT`, `KN_RELAY_KEY`, `KN_RELAY_BANLIST`, `KN_RELAY_METRICS`
    /// (adresse, ou `off`), `KN_RELAY_EGRESS_ALERT_MBPS`, `KN_RELAY_GLOBAL_CAP_MBPS` ;
    /// les comptes : `KN_RELAY_ACCOUNTS` (`on` ou `off`), `KN_RELAY_ACCOUNTS_DATABASE`,
    /// `KN_RELAY_ACCOUNTS_SECRET_KEY`, `KN_RELAY_ACCOUNTS_PUBLIC_URL`, `KN_RELAY_SMTP_HOST`,
    /// `KN_RELAY_SMTP_PORT`, `KN_RELAY_SMTP_STARTTLS`, `KN_RELAY_SMTP_USER`,
    /// `KN_RELAY_SMTP_PASSWORD_FILE`, `KN_RELAY_SMTP_FROM` ; un fournisseur d'identité :
    /// `KN_RELAY_SSO_NAME`, `KN_RELAY_SSO_ISSUER`, `KN_RELAY_SSO_CLIENT_ID`,
    /// `KN_RELAY_SSO_CLIENT_SECRET_FILE`, `KN_RELAY_SSO_DOMAINS`, `KN_RELAY_SSO_ONLY`,
    /// `KN_RELAY_SSO_STRICT`.
    pub fn apply_env(&mut self, get: impl Fn(&str) -> Option<String>) -> Result<()> {
        let get = |k: &str| get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        if let Some(d) = get("KN_RELAY_DOMAIN") {
            let default_cert = Config { domain: self.domain.clone(), ..Config::default() };
            let follow = self.cert == Config::default().cert || self.cert == default_cert.cert;
            self.domain = d.to_ascii_lowercase();
            if follow {
                self.cert = PathBuf::from(format!("/certs/certificates/{}.crt", self.domain));
                self.key = PathBuf::from(format!("/certs/certificates/{}.key", self.domain));
            }
        }
        if let Some(v) = get("KN_RELAY_LISTEN") {
            self.listen = v.parse().with_context(|| format!("KN_RELAY_LISTEN : {v}"))?;
        }
        if let Some(v) = get("KN_RELAY_PUBLIC_PORT") {
            self.public_port = Some(v.parse().with_context(|| format!("KN_RELAY_PUBLIC_PORT : {v}"))?);
        }
        if let Some(v) = get("KN_RELAY_TLS_ZONE") {
            self.tls_zone = Some(if v == "off" { String::new() } else { v.to_ascii_lowercase() });
        }
        if let Some(v) = get("KN_RELAY_CERT") {
            self.cert = v.into();
        }
        if let Some(v) = get("KN_RELAY_KEY") {
            self.key = v.into();
        }
        if let Some(v) = get("KN_RELAY_BANLIST") {
            self.banlist = Some(v.into());
        }
        if let Some(v) = get("KN_RELAY_METRICS") {
            self.metrics.listen = if v == "off" { None } else { Some(v.parse().with_context(|| format!("KN_RELAY_METRICS : {v}"))?) };
        }
        if let Some(v) = get("KN_RELAY_EGRESS_ALERT_MBPS") {
            self.egress_alert_mbps = v.parse().context("KN_RELAY_EGRESS_ALERT_MBPS")?;
        }
        if let Some(v) = get("KN_RELAY_GLOBAL_CAP_MBPS") {
            self.global_cap_mbps = v.parse().context("KN_RELAY_GLOBAL_CAP_MBPS")?;
        }
        let a = &mut self.accounts;
        if let Some(v) = get("KN_RELAY_ACCOUNTS") {
            a.enabled = parse_switch(&v).with_context(|| format!("KN_RELAY_ACCOUNTS : {v}"))?;
        }
        if let Some(v) = get("KN_RELAY_ACCOUNTS_DATABASE") {
            a.database = v.into();
        }
        if let Some(v) = get("KN_RELAY_ACCOUNTS_SECRET_KEY") {
            a.secret_key = v.into();
        }
        if let Some(v) = get("KN_RELAY_ACCOUNTS_PUBLIC_URL") {
            a.public_url = Some(v);
        }
        if let Some(host) = get("KN_RELAY_SMTP_HOST") {
            let smtp = a.smtp.get_or_insert_with(|| SmtpConfig {
                host: String::new(),
                port: default_smtp_port(),
                starttls: true,
                user: None,
                password_file: None,
                from: String::new(),
            });
            smtp.host = host;
        }
        if let Some(smtp) = a.smtp.as_mut() {
            if let Some(v) = get("KN_RELAY_SMTP_PORT") {
                smtp.port = v.parse().with_context(|| format!("KN_RELAY_SMTP_PORT : {v}"))?;
            }
            if let Some(v) = get("KN_RELAY_SMTP_STARTTLS") {
                smtp.starttls = parse_switch(&v).with_context(|| format!("KN_RELAY_SMTP_STARTTLS : {v}"))?;
            }
            if let Some(v) = get("KN_RELAY_SMTP_USER") {
                smtp.user = Some(v);
            }
            if let Some(v) = get("KN_RELAY_SMTP_PASSWORD_FILE") {
                smtp.password_file = Some(v.into());
            }
            if let Some(v) = get("KN_RELAY_SMTP_FROM") {
                smtp.from = v;
            }
        }
        // Appareils approuvés (`.env` du compose : RELAY_APPROVAL, RELAY_MANAGERS ; le mot de passe de
        // /gestion dans config/gestion, pris s'il existe).
        if let Some(v) = get("KN_RELAY_APPROVAL") {
            self.access.approval = parse_switch(&v).with_context(|| format!("KN_RELAY_APPROVAL : {v}"))?;
        }
        if let Some(v) = get("KN_RELAY_APPROVAL_DATABASE") {
            self.access.database = v.into();
        }
        if let Some(v) = get("KN_RELAY_MANAGER_PASSWORD_FILE") {
            self.access.password_file = Some(v.into());
        }
        if let Some(v) = get("KN_RELAY_MANAGERS") {
            self.access.managers = v.split([',', ' ']).map(str::trim).filter(|m| !m.is_empty()).map(str::to_lowercase).collect();
        }
        // Un fournisseur d'identité par l'environnement (`.env` du compose) : il remplace celui
        // de relay.toml qui a le même émetteur, sinon s'ajoute.
        if let (Some(issuer), Some(client_id)) = (get("KN_RELAY_SSO_ISSUER"), get("KN_RELAY_SSO_CLIENT_ID")) {
            let sso = SsoConfig {
                name: get("KN_RELAY_SSO_NAME").unwrap_or_else(|| issuer.clone()),
                issuer: issuer.trim_end_matches('/').to_string(),
                client_id,
                client_secret_file: get("KN_RELAY_SSO_CLIENT_SECRET_FILE").unwrap_or_else(|| "/config/sso_secret".into()).into(),
                domains: get("KN_RELAY_SSO_DOMAINS")
                    .map(|d| d.split([',', ' ']).map(str::trim).filter(|d| !d.is_empty()).map(str::to_lowercase).collect())
                    .unwrap_or_default(),
                only: match get("KN_RELAY_SSO_ONLY") {
                    Some(v) => parse_switch(&v).with_context(|| format!("KN_RELAY_SSO_ONLY : {v}"))?,
                    None => false,
                },
                strict: match get("KN_RELAY_SSO_STRICT") {
                    Some(v) => parse_switch(&v).with_context(|| format!("KN_RELAY_SSO_STRICT : {v}"))?,
                    None => true,
                },
            };
            a.sso.retain(|s| s.issuer != sso.issuer);
            a.sso.push(sso);
        }
        Ok(())
    }

    fn check(&self) -> Result<()> {
        let ok = !self.domain.is_empty()
            && self.domain.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        anyhow::ensure!(ok, "domaine invalide : {}", self.domain);
        anyhow::ensure!(self.public_port != Some(0), "port public invalide : 0");
        if let Some(zone) = self.tls_zone.as_deref().filter(|z| !z.is_empty()) {
            let ok = zone.len() <= 200 && zone.split('.').count() >= 2 && zone.split('.').all(|l| !l.is_empty() && l.len() <= 63 && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
            anyhow::ensure!(ok, "tls_zone invalide : {zone}");
            anyhow::ensure!(zone != self.domain, "tls_zone : une zone à part du domaine du relais, que son certificat ne couvre pas (station.{})", self.domain);
        }
        if let Some(url) = &self.accounts.public_url {
            anyhow::ensure!(url.starts_with("https://") && url.len() > 8 && !url.ends_with('/'), "[accounts] public_url : https://… sans / final ({url})");
        }
        if let Some(smtp) = &self.accounts.smtp {
            anyhow::ensure!(!smtp.host.is_empty(), "[accounts.smtp] host manque");
            anyhow::ensure!(smtp.from.contains('@'), "[accounts.smtp] from manque (KyberNow <comptes@exemple.org>)");
        }
        for sso in &self.accounts.sso {
            anyhow::ensure!(!sso.name.trim().is_empty() && sso.name.len() <= 60, "[[accounts.sso]] name : 1 à 60 caractères");
            anyhow::ensure!(sso.issuer.starts_with("https://") && sso.issuer.len() > 8, "[[accounts.sso]] issuer : https://… ({})", sso.issuer);
            anyhow::ensure!(!sso.client_id.is_empty(), "[[accounts.sso]] client_id manque ({})", sso.name);
        }
        anyhow::ensure!(self.accounts.sso.len() <= 8, "[[accounts.sso]] : 8 fournisseurs au plus");
        Ok(())
    }

    /// L'adresse publique des pages : `public_url`, ou `https://<domaine>[:port]`.
    pub fn public_url(&self, link_port: u16) -> String {
        match &self.accounts.public_url {
            Some(url) => url.clone(),
            None if link_port == 443 => format!("https://{}", self.domain),
            None => format!("https://{}:{link_port}", self.domain),
        }
    }

    /// La zone de bout en bout annoncée aux Stations : `None` si elle est
    /// coupée, ou si le port public n'est pas le 443 (l'autorité de
    /// certification ne valide le défi TLS-ALPN-01 que sur le 443).
    pub fn tls_zone(&self, link_port: u16) -> Option<String> {
        if link_port != 443 {
            return None;
        }
        match &self.tls_zone {
            None => Some(format!("station.{}", self.domain)),
            Some(z) if z.is_empty() => None,
            Some(z) => Some(z.clone()),
        }
    }

    /// Le port des liens.
    pub fn link_port(&self, bound: u16) -> u16 {
        self.public_port.unwrap_or(bound)
    }
}

/// `on`/`off`, `true`/`false`, `yes`/`no`, `1`/`0`.
fn parse_switch(v: &str) -> Result<bool> {
    match v.to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        _ => anyhow::bail!("on ou off attendu"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_puis_environnement() {
        let mut cfg: Config = toml::from_str(
            r#"
            domain = "relais.exemple.org"
            [limits]
            clients_per_station = 3
            "#,
        )
        .unwrap();
        assert_eq!(cfg.limits.clients_per_station, 3);
        assert_eq!(cfg.limits.flows_per_client, 4);
        cfg.apply_env(|k| match k {
            "KN_RELAY_LISTEN" => Some("127.0.0.1:9443".into()),
            "KN_RELAY_METRICS" => Some("off".into()),
            _ => None,
        })
        .unwrap();
        assert_eq!(cfg.listen.port(), 9443);
        assert!(cfg.metrics.listen.is_none());
        assert!(toml::from_str::<Config>("inconnu = 1").is_err());
    }

    /// Un compose plus ancien que l'image se signale ; hors de Docker Compose, rien.
    #[test]
    fn stale_compose_warns() {
        assert!(stale_compose(|_| None).is_none());
        let domain_only = |k: &str| (k == "KN_RELAY_DOMAIN").then(|| "relais.exemple.org".to_string());
        let warning = stale_compose(domain_only).unwrap();
        assert!(warning.contains(&format!("révision 1, attendue {COMPOSE_REVISION}")) && warning.contains(COMPOSE_ONCE), "{warning}");
        // Depuis la révision 3, la nuit reprend le compose : plus ancien, il a été retouché à la main.
        let rev3 = |k: &str| match k {
            "KN_RELAY_DOMAIN" => Some("relais.exemple.org".to_string()),
            "KN_RELAY_COMPOSE" => Some("3".to_string()),
            _ => None,
        };
        let warning = stale_compose(rev3).unwrap();
        assert!(warning.contains("retouché à la main") && !warning.contains(COMPOSE_ONCE), "{warning}");
        let current = |k: &str| match k {
            "KN_RELAY_DOMAIN" => Some("relais.exemple.org".to_string()),
            "KN_RELAY_COMPOSE" => Some(COMPOSE_REVISION.to_string()),
            _ => None,
        };
        assert!(stale_compose(current).is_none());
        let compose = include_str!("../docker-compose.yml");
        assert!(compose.contains(&format!("KN_RELAY_COMPOSE: \"{COMPOSE_REVISION}\"")), "docker-compose.yml : KN_RELAY_COMPOSE pas à jour");
    }

    /// SSO (docs/relais-prive-et-sso.md, 2) : relay.toml, puis un fournisseur par l'environnement.
    #[test]
    fn fournisseurs_d_identite() {
        let mut cfg: Config = toml::from_str(
            r#"
            domain = "relais.exemple.org"
            [accounts]
            enabled = true
            [[accounts.sso]]
            name = "Keycloak"
            issuer = "https://auth.exemple.org/realms/maison"
            client_id = "kybernow"
            client_secret_file = "/config/keycloak"
            "#,
        )
        .unwrap();
        assert_eq!(cfg.accounts.sso.len(), 1);
        assert!(!cfg.accounts.sso[0].only && cfg.accounts.sso[0].domains.is_empty());
        assert!(cfg.accounts.sso[0].strict, "strict par défaut");
        cfg.apply_env(|k| match k {
            "KN_RELAY_SSO_NAME" => Some("Hôtel".into()),
            "KN_RELAY_SSO_ISSUER" => Some("https://login.microsoftonline.com/t/v2.0/".into()),
            "KN_RELAY_SSO_CLIENT_ID" => Some("abc".into()),
            "KN_RELAY_SSO_DOMAINS" => Some("LesLignes.fr, autre.fr".into()),
            "KN_RELAY_SSO_ONLY" => Some("on".into()),
            "KN_RELAY_SSO_STRICT" => Some("off".into()),
            _ => None,
        })
        .unwrap();
        let e = &cfg.accounts.sso[1];
        assert_eq!((e.issuer.as_str(), e.domains.clone(), e.only, e.strict), ("https://login.microsoftonline.com/t/v2.0", vec!["leslignes.fr".to_string(), "autre.fr".to_string()], true, false));
        assert_eq!(e.client_secret_file, PathBuf::from("/config/sso_secret"));
        cfg.check().unwrap();
        cfg.accounts.sso[0].issuer = "http://auth.exemple.org".into();
        assert!(cfg.check().is_err(), "HTTPS seulement");
        // Le modèle se lit, ses blocs décommentés compris.
        let example = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/relay.toml.example")).unwrap();
        // Un bloc du modèle, décommenté, jusqu'à la première ligne vide.
        let block = |head: &str| -> String {
            let start = example.find(head).unwrap();
            example[start..]
                .lines()
                .take_while(|l| !l.trim().is_empty())
                .map(|l| l.strip_prefix("# ").unwrap_or(l))
                .map(|l| format!("{l}\n"))
                .collect()
        };
        let toml_text = format!("domain = \"relais.exemple.org\"\n[accounts]\n{}{}", block("# [[accounts.sso]]"), block("# [access]"));
        let cfg: Config = toml::from_str(&toml_text).unwrap();
        assert_eq!(cfg.accounts.sso[0].domains, ["leslignes.fr"]);
        assert!(cfg.access.approval && cfg.access.managers == ["lea@leslignes.fr"]);
    }

    #[test]
    fn le_certificat_suit_le_domaine() {
        let mut cfg = Config::default();
        cfg.apply_env(|k| (k == "KN_RELAY_DOMAIN").then(|| "Relais.Exemple.org".to_string())).unwrap();
        assert_eq!(cfg.domain, "relais.exemple.org");
        assert_eq!(cfg.cert, PathBuf::from("/certs/certificates/relais.exemple.org.crt"));
        assert!(cfg.check().is_ok());
        assert_eq!(cfg.link_port(8443), 8443);
    }

    /// Le 443 dehors renvoyé vers le 8443 de la machine (le relais public) :
    /// les liens annoncent le 443 ; une variable vide (`RELAY_PUBLIC_PORT=`
    /// du compose) laisse le port d'écoute.
    #[test]
    fn port_public_annonce() {
        let mut cfg = Config::default();
        cfg.apply_env(|k| (k == "KN_RELAY_PUBLIC_PORT").then(|| "443".to_string())).unwrap();
        assert_eq!((cfg.listen.port(), cfg.link_port(cfg.listen.port())), (8443, 443));
        let mut cfg = Config::default();
        cfg.apply_env(|k| (k == "KN_RELAY_PUBLIC_PORT").then(String::new)).unwrap();
        assert_eq!(cfg.link_port(8443), 8443);
        let mut cfg = Config::default();
        assert!(cfg.apply_env(|k| (k == "KN_RELAY_PUBLIC_PORT").then(|| "0".to_string())).and_then(|_| cfg.check()).is_err());
    }

    /// La zone de bout en bout : `station.<domaine>` par défaut, au 443 seulement ; `off` la coupe ;
    /// jamais le domaine lui-même (son certificat générique la couvrirait).
    #[test]
    fn zone_de_bout_en_bout() {
        let cfg = Config::default();
        assert_eq!(cfg.tls_zone(443).as_deref(), Some("station.share.kybernow.app"));
        assert_eq!(cfg.tls_zone(8443), None, "le défi TLS-ALPN-01 ne se valide qu'au 443");
        let mut cfg = Config::default();
        cfg.apply_env(|k| (k == "KN_RELAY_TLS_ZONE").then(|| "off".to_string())).unwrap();
        assert_eq!(cfg.tls_zone(443), None);
        let cfg: Config = toml::from_str("tls_zone = \"\"").unwrap();
        assert_eq!(cfg.tls_zone(443), None);
        let mut cfg = Config::default();
        cfg.apply_env(|k| (k == "KN_RELAY_TLS_ZONE").then(|| "E2E.Exemple.org".to_string())).unwrap();
        assert!(cfg.check().is_ok());
        assert_eq!(cfg.tls_zone(443).as_deref(), Some("e2e.exemple.org"));
        for bad in ["share.kybernow.app", "a..b", "seul", "a b.org"] {
            let cfg = Config { tls_zone: Some(bad.into()), ..Config::default() };
            assert!(cfg.check().is_err(), "{bad}");
        }
    }

    #[test]
    fn comptes_coupes_par_defaut() {
        let cfg = Config::default();
        assert!(!cfg.accounts.enabled && cfg.accounts.smtp.is_none());
        assert_eq!(cfg.public_url(8443), "https://share.kybernow.app:8443");
        assert_eq!(cfg.public_url(443), "https://share.kybernow.app");
        let mut cfg: Config = toml::from_str(
            r#"
            [accounts]
            enabled = true
            database = "/data/a.db"
            public_url = "https://relais.exemple.org"
            [accounts.smtp]
            host = "smtp.exemple.org"
            user = "relais"
            password_file = "/run/secrets/smtp"
            from = "KyberNow <comptes@exemple.org>"
            "#,
        )
        .unwrap();
        let smtp = cfg.accounts.smtp.clone().unwrap();
        assert_eq!((smtp.port, smtp.starttls), (587, true));
        assert_eq!(cfg.public_url(8443), "https://relais.exemple.org");
        assert!(cfg.check().is_ok());
        cfg.apply_env(|k| match k {
            "KN_RELAY_ACCOUNTS" => Some("off".into()),
            "KN_RELAY_SMTP_PORT" => Some("465".into()),
            "KN_RELAY_SMTP_STARTTLS" => Some("no".into()),
            _ => None,
        })
        .unwrap();
        let smtp = cfg.accounts.smtp.clone().unwrap();
        assert!(!cfg.accounts.enabled);
        assert_eq!((smtp.port, smtp.starttls), (465, false));
        // Le SMTP par l'environnement seul.
        let mut cfg = Config::default();
        cfg.apply_env(|k| match k {
            "KN_RELAY_ACCOUNTS" => Some("on".into()),
            "KN_RELAY_SMTP_HOST" => Some("smtp.exemple.org".into()),
            _ => None,
        })
        .unwrap();
        assert!(cfg.accounts.enabled);
        assert!(cfg.check().is_err(), "l'expéditeur manque");
        assert!(toml::from_str::<Config>("[accounts]\npublic_url = \"http://x\"").unwrap().check().is_err());
        assert!(cfg.apply_env(|k| (k == "KN_RELAY_ACCOUNTS").then(|| "peut-être".into())).is_err());
    }
}
