//! Le relais de KyberNow (docs/relais.md) : partage et accès à son ordinateur
//! hors de chez soi. Un seul port, en TCP et en UDP.
//!
//! - [`hub`] : Stations, clients, messages, flux TCP et UDP, codes ;
//! - `quic` et `tcp` : les connexions entrantes et leurs limites ;
//! - [`web`], [`pages`] et [`assets`] : les pages du relais (accueil, saisie du code), leurs
//!   fichiers embarqués et le mandataire du navigateur ; [`ui`] et [`textes`] : leurs composants
//!   et leurs textes ;
//! - [`journal`] : les journaux déposés par les téléviseurs et Link OS, chiffrés sur l'appareil ;
//! - [`accounts`] : les comptes KyberNow (`/compte/…`, docs/comptes.md), coupés par défaut ;
//! - [`certs`] : le certificat relu à chaud ; [`metrics`] : Prometheus.

pub mod assets;
pub mod certs;
pub mod codes;
pub mod accounts;
pub mod approval;
pub mod gestion;
pub mod gestion_pages;
pub mod config;
mod counted;
pub mod hub;
pub mod journal;
pub mod legal;
pub mod limits;
pub mod metrics;
pub mod pages;
pub mod textes;
pub mod ui;
#[cfg(all(test, feature = "vitrine"))]
mod vitrine;
pub mod quic;
mod tcp;
pub mod web;

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::accounts::Accounts;
use crate::certs::CertStore;
use crate::config::Config;
use crate::hub::Hub;
use crate::limits::Banlist;

/// Un relais lancé ; il s'arrête quand on le lâche.
pub struct Relay {
    /// L'adresse liée (TCP et UDP).
    pub addr: SocketAddr,
    pub metrics_addr: Option<SocketAddr>,
    pub hub: Arc<Hub>,
    endpoint: quinn::Endpoint,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.endpoint.close(0u32.into(), b"arret");
        for t in &self.tasks {
            t.abort();
        }
    }
}

/// TCP et UDP sur le même port (port 0 : un port libre dans les deux).
fn bind(listen: SocketAddr) -> Result<(std::net::TcpListener, std::net::UdpSocket)> {
    for _ in 0..32 {
        let tcp = std::net::TcpListener::bind(listen).with_context(|| format!("TCP {listen}"))?;
        let addr = tcp.local_addr()?;
        match quic::bind_udp(addr) {
            Ok(udp) => {
                tcp.set_nonblocking(true)?;
                return Ok((tcp, udp));
            }
            Err(e) if listen.port() != 0 => return Err(e).with_context(|| format!("UDP {addr}")),
            Err(_) => continue,
        }
    }
    anyhow::bail!("pas de port libre en TCP et en UDP")
}

/// Lance le relais.
pub async fn start(cfg: Config) -> Result<Relay> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let cfg = Arc::new(cfg);
    let certs = CertStore::new(cfg.cert.clone(), cfg.key.clone(), &cfg.domain);
    let banlist = Banlist::new(cfg.banlist.clone());
    let (tcp, udp) = bind(cfg.listen)?;
    let addr = tcp.local_addr()?;
    let link_port = cfg.link_port(addr.port());
    let accounts = if cfg.accounts.enabled {
        let mut accounts = Accounts::open(&cfg.accounts, cfg.public_url(link_port)).map_err(|e| {
            // Le cas le plus courant d'une installation : `data/` créé par Docker, à root.
            let denied = e
                .chain()
                .any(|c| c.downcast_ref::<std::io::Error>().is_some_and(|io| io.kind() == std::io::ErrorKind::PermissionDenied));
            if denied {
                e.context("comptes : le relais (utilisateur 65532 de l'image) ne peut pas écrire la base ni sa clé ; avec docker compose : sudo chown 65532:65532 data, puis docker compose up -d relay")
            } else {
                e.context("comptes")
            }
        })?;
        accounts.approval_required = cfg.access.approval;
        accounts.managers = cfg.access.managers.clone();
        tracing::info!(base = %cfg.accounts.database.display(), smtp = cfg.accounts.smtp.is_some(), "comptes KyberNow ouverts");
        Some(Arc::new(accounts))
    } else {
        None
    };
    let hub = Hub::new(cfg.clone(), certs.clone(), banlist.clone(), accounts);
    if cfg.access.approval {
        let approvals = crate::approval::Approvals::open(&cfg.access.database).context("appareils approuvés")?;
        tracing::info!(base = %cfg.access.database.display(), "appareils approuvés : chaque app et chaque Station attend l'accord du gestionnaire");
        let _ = hub.approvals.set(Arc::new(approvals));
    }
    hub.link_port.store(link_port, Ordering::Relaxed);

    let quic_cfg = quic::server_config(certs.clone())?;
    let endpoint = quic::endpoint(udp, quic_cfg.clone())?;
    let tls = Arc::new(tcp::TlsConfigs::new(certs.clone())?);
    let mut tasks = vec![
        tokio::spawn(quic::run(hub.clone(), endpoint.clone(), quic_cfg)),
        tokio::spawn(tcp::run(hub.clone(), TcpListener::from_std(tcp)?, tls)),
        certs.watch(),
    ];
    {
        let (hub, banlist) = (hub.clone(), banlist.clone());
        tasks.push(tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(30));
            loop {
                tick.tick().await;
                banlist.reload_if_changed();
                hub.sweep();
                if let Some(accounts) = hub.accounts.clone() {
                    let _ = tokio::task::spawn_blocking(move || accounts.sweep()).await;
                }
            }
        }));
    }
    {
        // Un droit, un compte ou une session web qui change : les Stations concernées redemandent aussitôt
        // si leurs sessions d'écran valent encore.
        let hub = hub.clone();
        tasks.push(tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let Some(accounts) = hub.accounts.clone() else { return };
                let _ = tokio::task::spawn_blocking(move || accounts.screens_watch()).await;
            }
        }));
    }
    {
        // Les clients d'une Station sans flux ni connexion : renvoyés.
        let hub = hub.clone();
        tasks.push(tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(5));
            loop {
                tick.tick().await;
                hub.sweep_idle_clients();
            }
        }));
    }
    if let Some(accounts) = hub.accounts.clone() {
        // Un droit retiré ferme la connexion directe de qui l'avait.
        tasks.push(tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_secs(2));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tick.tick().await;
                let accounts = accounts.clone();
                let _ = tokio::task::spawn_blocking(move || accounts.check_accesses()).await;
            }
        }));
    }
    tasks.push(tokio::spawn(egress_monitor(hub.clone())));
    let metrics_addr = match cfg.metrics.listen {
        Some(m) => {
            let listener = TcpListener::bind(m).await.with_context(|| format!("métriques {m}"))?;
            let bound = listener.local_addr()?;
            let h = hub.clone();
            let render: Arc<dyn Fn() -> String + Send + Sync> = Arc::new(move || h.metrics.render(&h.gauges()));
            tasks.push(tokio::spawn(metrics::serve(listener, render)));
            Some(bound)
        }
        None => None,
    };
    tracing::info!(%addr, domain = %cfg.domain, "relais en écoute (TCP et UDP)");
    Ok(Relay { addr, metrics_addr, hub, endpoint, tasks })
}

/// Débit relayé sur 10 s ; un avertissement au-delà de `egress_alert_mbps`.
async fn egress_monitor(hub: Arc<Hub>) {
    let mut tick = tokio::time::interval(Duration::from_secs(10));
    let (mut last_bytes, mut last_at) = (hub.metrics.egress_total(), Instant::now());
    let mut last_alert: Option<Instant> = None;
    loop {
        tick.tick().await;
        let (bytes, now) = (hub.metrics.egress_total(), Instant::now());
        let secs = now.duration_since(last_at).as_secs_f64().max(0.001);
        let kbps = ((bytes - last_bytes) as f64 * 8.0 / 1000.0 / secs) as u64;
        hub.metrics.set_egress_kbps(kbps);
        let alert = hub.cfg.egress_alert_mbps;
        if alert > 0 && kbps / 1000 >= alert && last_alert.is_none_or(|t| now.duration_since(t) > Duration::from_secs(60)) {
            tracing::warn!(mbps = kbps / 1000, seuil = alert, "débit relayé au-dessus du seuil d'alerte");
            last_alert = Some(now);
        }
        (last_bytes, last_at) = (bytes, now);
    }
}
