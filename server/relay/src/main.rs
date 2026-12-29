//! `kybernow-relay` : le relais de KyberNow.
//!
//! - `kybernow-relay [--config /config/relay.toml]` : lance le relais ;
//! - `kybernow-relay --healthcheck` : contrôle de santé de Docker (`/healthz`
//!   sur l'adresse des métriques), code de sortie 0 ou 1 ;
//! - `kybernow-relay --version` ;
//! - `kybernow-relay accounts add <e-mail> [--name <nom>] [--password-file <fichier>]` :
//!   crée un compte déjà vérifié (docs/comptes.md : sans SMTP, l'administrateur du
//!   relais crée les comptes) ; sans `--password-file`, le mot de passe se lit sur
//!   l'entrée standard ;
//! - `kybernow-relay accounts demo <e-mail> --station <identifiant ou nom> [--name <nom>] [--password-file <fichier>]` :
//!   crée, ou remet à neuf, le compte de démonstration de l'App Review (docs/comptes.md, « Compte de
//!   démonstration ») : sans double authentification, et il ne peut pas en ajouter ; droit Session sur la Station ;
//! - `kybernow-relay appareils liste|accepter <code>|refuser <code>|retirer <code>` : les appareils d'un
//!   relais à appareils approuvés (docs/relais-prive-et-sso.md, 3), dans `[access] database` ;
//! - `kybernow-relay comptes liste|suspendre <adresse>|reprendre <adresse>|verifier <adresse>|supprimer <adresse>` : les
//!   comptes du relais (docs/relais-prive-et-sso.md, 6), comme l'onglet « Comptes » de `/gestion`.

use std::path::PathBuf;
use std::process::ExitCode;

use kybernow_relay::config::Config;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut config: Option<PathBuf> = std::env::var_os("KN_RELAY_CONFIG").map(PathBuf::from);
    let mut healthcheck = false;
    let mut command: Option<Vec<String>> = None;
    let mut devices: Option<Vec<String>> = None;
    let mut people: Option<Vec<String>> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--config" => config = args.next().map(PathBuf::from),
            "--healthcheck" => healthcheck = true,
            "accounts" => command = Some(args.by_ref().collect()),
            "appareils" | "devices" => devices = Some(args.by_ref().collect()),
            "comptes" => people = Some(args.by_ref().collect()),
            "--version" => {
                println!("kybernow-relay {}", kybernow_relay::hub::VERSION);
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("argument inconnu : {other}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let config = config.unwrap_or_else(|| PathBuf::from("/config/relay.toml"));
    let cfg = match Config::load(Some(&config)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("réglages : {e:#}");
            return ExitCode::from(2);
        }
    };
    if let Some(command) = command {
        return accounts_command(&cfg, &command);
    }
    if let Some(command) = devices {
        return devices_command(&cfg, &command);
    }
    if let Some(command) = people {
        return people_command(&cfg, &command);
    }
    if healthcheck {
        let ok = cfg.metrics.listen.is_some_and(kybernow_relay::metrics::healthcheck);
        return if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")))
        .with_target(false)
        // Pas de couleurs dans les journaux de Docker.
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .init();
    if let Some(warning) = kybernow_relay::config::stale_compose(|k| std::env::var(k).ok()) {
        tracing::warn!("{warning}");
    }
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("runtime : {e}");
            return ExitCode::FAILURE;
        }
    };
    rt.block_on(async move {
        let relay = match kybernow_relay::start(cfg).await {
            Ok(r) => r,
            Err(e) => {
                tracing::error!("démarrage impossible : {e:#}");
                return ExitCode::FAILURE;
            }
        };
        wait_for_stop().await;
        tracing::info!("arrêt du relais");
        drop(relay);
        ExitCode::SUCCESS
    })
}

const USAGE: &str = "usage : kybernow-relay [--config fichier.toml] [--healthcheck] [--version]\n        kybernow-relay [--config fichier.toml] accounts add <e-mail> [--name <nom>] [--password-file <fichier>]\n        kybernow-relay [--config fichier.toml] accounts demo <e-mail> --station <identifiant ou nom> [--name <nom>] [--password-file <fichier>]\n        kybernow-relay [--config fichier.toml] appareils liste | accepter <code> | refuser <code> | retirer <code>\n        kybernow-relay [--config fichier.toml] comptes liste | suspendre <adresse> | reprendre <adresse> | verifier <adresse> | supprimer <adresse> [--oui]";

/// Les comptes, ouverts depuis la ligne de commande (sans SMTP : pas d'e-mail).
fn open_accounts(cfg: &Config) -> anyhow::Result<kybernow_relay::accounts::Accounts> {
    use kybernow_relay::accounts::{Accounts, Keys, password::Hasher, store::Store, system_clock};
    let clock = system_clock();
    let keys = Keys::load_or_create(&cfg.accounts.secret_key)?;
    let store = Store::open(&cfg.accounts.database, clock())?;
    Ok(Accounts::with(store, keys, None, cfg.public_url(cfg.link_port(cfg.listen.port())), Hasher::new(), clock))
}

/// `kybernow-relay comptes …` : liste, suspendre, reprendre, vérifier, supprimer (docs/relais-prive-et-sso.md, 6).
fn people_command(cfg: &Config, command: &[String]) -> ExitCode {
    if !cfg.accounts.enabled {
        eprintln!("note : les comptes sont coupés sur ce relais ([accounts] enabled = false)");
    }
    let accounts = match open_accounts(cfg) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("comptes : {e:#}");
            return ExitCode::FAILURE;
        }
    };
    let email = command.get(1).map(String::as_str);
    let done = |r: anyhow::Result<String>| match r {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("comptes : {e:#}");
            ExitCode::FAILURE
        }
    };
    match (command.first().map(String::as_str), email) {
        (Some("liste" | "list") | None, _) => match accounts.db().all_accounts() {
            Ok(list) => {
                if list.is_empty() {
                    println!("aucun compte");
                }
                for (a, sso) in list {
                    let last = a.signed_in_at.map(kybernow_relay::accounts::store::iso).unwrap_or_else(|| "jamais connecté".into());
                    let state = if a.suspended() { "suspendu" } else { "actif" };
                    // Le numéro est celui que le journal du relais écrit (`compte=`).
                    println!("{:>5}  {:<32}  {:<24}  {:<8}  {:<4}  {last}", a.id, a.email, a.name, state, if sso { "SSO" } else { "-" });
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("comptes : {e:#}");
                ExitCode::FAILURE
            }
        },
        (Some("suspendre" | "suspend"), Some(e)) => done(accounts.suspend(e, true).map(|changed| {
            if changed { format!("{e} suspendu : ses sessions sont fermées, ses ordinateurs et ses droits restent") } else { format!("{e} était déjà suspendu") }
        })),
        (Some("reprendre" | "resume"), Some(e)) => done(accounts.suspend(e, false).map(|changed| {
            if changed { format!("{e} réactivé : il peut se reconnecter") } else { format!("{e} n'était pas suspendu") }
        })),
        (Some("verifier" | "verify"), Some(e)) => done(accounts.accept_person(e).map(|changed| {
            if changed { format!("{e} gère de nouveau ses équipes, et ce relais s'il en est gestionnaire") } else { format!("{e} n'attendait rien") }
        })),
        (Some("supprimer" | "delete"), Some(e)) => {
            if !command.iter().any(|a| a == "--oui" || a == "--yes") {
                eprintln!("supprimer efface le compte {e} et ses données, sans retour : ajoutez --oui pour confirmer (ou suspendez-le plutôt)");
                return ExitCode::from(2);
            }
            done(accounts.erase_by_email(e).map(|_| format!("{e} supprimé")))
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `kybernow-relay appareils …` : liste, accepter, refuser, retirer.
fn devices_command(cfg: &Config, command: &[String]) -> ExitCode {
    use kybernow_relay::approval::{Approvals, Status};
    let approvals = match Approvals::open(&cfg.access.database) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("appareils : {e:#}");
            return ExitCode::FAILURE;
        }
    };
    if !cfg.access.approval {
        eprintln!("note : les appareils approuvés sont coupés sur ce relais (RELAY_APPROVAL=on dans .env)");
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or_default();
    let code = || command.get(1).and_then(|c| kybernow_tunnel::device::normalize_code(c));
    let done = |ok: anyhow::Result<bool>, what: &str| match ok {
        Ok(true) => {
            println!("{what}");
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("appareil inconnu (il apparaît à sa première connexion)");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("appareils : {e:#}");
            ExitCode::FAILURE
        }
    };
    match (command.first().map(String::as_str), code()) {
        (Some("liste" | "list") | None, _) => match approvals.list() {
            Ok(list) => {
                if list.is_empty() {
                    println!("aucun appareil");
                }
                for d in list {
                    let status = match d.status {
                        Status::Pending => "en attente",
                        Status::Accepted => "accepté",
                        Status::Denied => "refusé",
                    };
                    println!("{}  {:<10}  {:<7}  {:<24}  {:<8}  {}", d.code, status, d.kind, d.name, d.version, d.ip);
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("appareils : {e:#}");
                ExitCode::FAILURE
            }
        },
        (Some("accepter" | "accept"), Some(c)) => done(approvals.decide(&c, Status::Accepted, now), &format!("{c} accepté")),
        (Some("refuser" | "deny"), Some(c)) => done(approvals.decide(&c, Status::Denied, now), &format!("{c} refusé")),
        (Some("retirer" | "remove"), Some(c)) => done(approvals.remove(&c), &format!("{c} retiré : il redemandera")),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `kybernow-relay accounts …`.
fn accounts_command(cfg: &Config, command: &[String]) -> ExitCode {
    use kybernow_relay::accounts::{Accounts, Keys, password::Hasher, store::Store, system_clock};
    let mut it = command.iter();
    let demo = match it.next().map(String::as_str) {
        Some("add") => false,
        Some("demo") => true,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let (mut email, mut name, mut password_file, mut station) = (None, String::new(), None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--name" => name = it.next().cloned().unwrap_or_default(),
            "--station" if demo => station = it.next().cloned(),
            "--password-file" => password_file = it.next().map(PathBuf::from),
            other if email.is_none() && !other.starts_with("--") => email = Some(other.to_string()),
            other => {
                eprintln!("argument inconnu : {other}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(email) = email else {
        eprintln!("l'adresse e-mail manque\n{USAGE}");
        return ExitCode::from(2);
    };
    if demo && station.is_none() {
        eprintln!("--station manque : l'ordinateur de démonstration\n{USAGE}");
        return ExitCode::from(2);
    }
    let password = match password_file {
        Some(p) => match std::fs::read_to_string(&p) {
            Ok(t) => t.trim_end_matches(['\r', '\n']).to_string(),
            Err(e) => {
                eprintln!("{} : {e}", p.display());
                return ExitCode::FAILURE;
            }
        },
        None => {
            if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                eprint!("Mot de passe (10 caractères au moins, visible à l'écran) : ");
            }
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_err() {
                return ExitCode::FAILURE;
            }
            line.trim_end_matches(['\r', '\n']).to_string()
        }
    };
    if !cfg.accounts.enabled {
        eprintln!("note : les comptes sont coupés sur ce relais ([accounts] enabled = false)");
    }
    let clock = system_clock();
    let opened = Keys::load_or_create(&cfg.accounts.secret_key).and_then(|keys| Ok((keys, Store::open(&cfg.accounts.database, clock())?)));
    let (keys, store) = match opened {
        Ok(o) => o,
        Err(e) => {
            eprintln!("comptes : {e:#}");
            return ExitCode::FAILURE;
        }
    };
    let accounts = Accounts::with(store, keys, None, cfg.public_url(cfg.link_port(cfg.listen.port())), Hasher::new(), clock);
    if let Some(station) = station {
        return match accounts.make_demo(&email, &name, &password, &station) {
            Ok(computer) => {
                println!("compte de démonstration prêt : adresse vérifiée, sans double authentification, droit Session sur « {computer} »");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("compte de démonstration non prêt : {e:#}");
                ExitCode::FAILURE
            }
        };
    }
    let name = if name.trim().is_empty() { email.split('@').next().unwrap_or("").to_string() } else { name };
    match accounts.add_verified(&email, &name, &password) {
        Ok(_) => {
            println!("compte créé, adresse vérifiée");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("compte non créé : {e:#}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(unix)]
async fn wait_for_stop() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("signal TERM");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
}

#[cfg(not(unix))]
async fn wait_for_stop() {
    let _ = tokio::signal::ctrl_c().await;
}
