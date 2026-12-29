//! Banc de la connexion directe dans de vrais réseaux (docs/connexion-directe.md,
//! « Banc ») : trois rôles, un par espace de noms Linux, avec les vrais sockets
//! et les vraies box du noyau. `tests/banc-reseaux.sh` les met en place.
//!
//! - `relais <dossier> <adresse:port>` : le vrai relais, certificat d'essai ;
//! - `station <dossier> <adresse:port>` : le vrai agent, une image à 60 par
//!   seconde à la place de Kyber ;
//! - `app <dossier> <adresse:port> <secondes>` : le vrai tunnel ; écrit une ligne
//!   JSON : le chemin, la latence avant et après, le plus long arrêt, les images perdues.
//!
//! L'offre passe par un flux `kyber_tcp` : ici, pas d'Admin.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kybernow_relay::config::Config;
use kybernow_tunnel::client::{ClientConfig, Tunnel};
use kybernow_tunnel::direct::{Ask, Offer, SystemNet};
use kybernow_tunnel::station::{Agent, AgentConfig, Incoming};
use kybernow_tunnel::{RelayAddr, Service, StationIdentity, StreamKind, id};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UdpSocket;
use tokio::time::{sleep, timeout};

fn micros() -> u64 {
    // Les trois rôles tournent sur la même machine : une seule horloge.
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as u64
}

fn relay_addr(dir: &Path, addr: SocketAddr) -> RelayAddr {
    let cert = CertificateDer::from_pem_file(dir.join("relais.pem")).expect("certificat du relais");
    RelayAddr { host: addr.ip().to_string(), port: addr.port(), pin: Some(id::fingerprint(&cert)) }
}

async fn relay(dir: PathBuf, addr: SocketAddr) {
    let key = rcgen::KeyPair::generate().unwrap();
    let cert = rcgen::CertificateParams::new(vec!["share.test".into(), "*.share.test".into()]).unwrap().self_signed(&key).unwrap();
    std::fs::write(dir.join("relais.key"), key.serialize_pem()).unwrap();
    std::fs::write(dir.join("relais.pem"), cert.pem()).unwrap();
    let mut cfg = Config { domain: "share.test".into(), listen: addr, cert: dir.join("relais.pem"), key: dir.join("relais.key"), ..Config::default() };
    cfg.metrics.listen = None;
    let _relay = kybernow_relay::start(cfg).await.expect("relais");
    std::future::pending::<()>().await;
}

/// 60 images par seconde vers qui l'a demandé : [image][morceau][total][départ].
async fn picture(mbit: u32) -> SocketAddr {
    let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = s.local_addr().unwrap();
    let packets = (mbit * 1_000_000 / 8 / 60 / 1200).clamp(1, 255) as u8;
    tokio::spawn(async move {
        let mut buf = [0u8; 2048];
        let (_, to) = s.recv_from(&mut buf).await.unwrap();
        let mut tick = tokio::time::interval(Duration::from_micros(16_667));
        for image in 0u32.. {
            tick.tick().await;
            let at = micros();
            for i in 0..packets {
                let mut p = vec![0u8; 1200];
                p[..4].copy_from_slice(&image.to_be_bytes());
                p[4] = i;
                p[5] = packets;
                p[6..14].copy_from_slice(&at.to_be_bytes());
                let _ = s.send_to(&p, to).await;
            }
        }
    });
    addr
}

async fn station(dir: PathBuf, addr: SocketAddr, mbit: u32) {
    let identity = Arc::new(StationIdentity::generate().unwrap());
    let (agent, mut incoming) = Agent::start(AgentConfig {
        relay: relay_addr(&dir, addr),
        identity: identity.clone(),
        admin_fp: format!("sha256:{}", ["ab"; 32].join(":")),
        version: "banc".into(),
        roots: None,
        force_tcp: false,
        browser_tls: false,
        net: SystemNet::shared(),
    });
    let agent = Arc::new(agent);
    std::fs::write(dir.join("station"), identity.id()).unwrap();
    let kyber = picture(mbit).await;
    while let Some(event) = incoming.recv().await {
        match event {
            Incoming::Flow(req) => req.accept("127.0.0.1:0".parse().unwrap(), kyber).unwrap(),
            Incoming::Stream { header, mut stream } if header.kind == StreamKind::KyberTcp => {
                let agent = agent.clone();
                tokio::spawn(async move {
                    let mut asked = String::new();
                    if stream.read_to_string(&mut asked).await.is_ok()
                        && let Ok(ask) = serde_json::from_str::<Ask>(&asked)
                    {
                        let answer = match agent.direct_offer(&header.client, &ask) {
                            Ok(offer) => serde_json::to_string(&offer).unwrap(),
                            Err(e) => e.to_string(),
                        };
                        let _ = stream.write_all(answer.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                });
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct Image {
    pieces: u32,
    done: Option<(Instant, u64)>,
}

async fn connect(tunnel: &Tunnel) -> Result<(), String> {
    let ask = tunnel.direct_ask().await.map_err(|e| e.to_string())?;
    let mut s = tunnel.open_stream(Service::KyberTcp).await.map_err(|e| e.to_string())?;
    s.write_all(serde_json::to_string(&ask).unwrap().as_bytes()).await.map_err(|e| e.to_string())?;
    s.shutdown().await.map_err(|e| e.to_string())?;
    let mut answer = String::new();
    s.read_to_string(&mut answer).await.map_err(|e| e.to_string())?;
    let offer: Offer = serde_json::from_str(&answer).map_err(|_| answer)?;
    tunnel.direct_connect(&offer).await.map(|_| ()).map_err(|e| e.to_string())
}

fn median(mut v: Vec<u64>) -> f64 {
    v.sort_unstable();
    v.get(v.len() / 2).map_or(f64::NAN, |us| *us as f64 / 1000.0)
}

async fn app(dir: PathBuf, addr: SocketAddr, seconds: u64) {
    let station = std::fs::read_to_string(dir.join("station")).expect("la Station d'abord");
    let tunnel = timeout(Duration::from_secs(12), Tunnel::open(ClientConfig::new(relay_addr(&dir, addr), station))).await.expect("tunnel : délai").expect("tunnel");
    tunnel.cap_packets();
    assert!(tunnel.wait_station(Duration::from_secs(8)).await, "Station absente");
    let transport = tunnel.stats().transport.map(|t| t.as_str()).unwrap_or("?");
    let mut flow = tunnel.open_flow(tunnel.new_key()).await.expect("flux");
    flow.send(b"image");
    let images: Arc<Mutex<BTreeMap<u32, Image>>> = Arc::default();
    let seen = images.clone();
    tokio::spawn(async move {
        while let Some(p) = flow.recv().await {
            let n = u32::from_be_bytes(p[..4].try_into().unwrap());
            let at = u64::from_be_bytes(p[6..14].try_into().unwrap());
            let mut all = seen.lock().unwrap();
            let i = all.entry(n).or_default();
            i.pieces += 1;
            if i.pieces == u32::from(p[5]) {
                i.done = Some((Instant::now(), micros().saturating_sub(at)));
            }
        }
    });
    let last = || images.lock().unwrap().keys().next_back().copied().unwrap_or(0);
    sleep(Duration::from_millis(1500)).await;
    let first = last();
    let latency = |from: u32, to: u32| median(images.lock().unwrap().range(from..to).filter_map(|(_, i)| i.done.map(|d| d.1)).collect());
    let before = latency(first.saturating_sub(60), first);
    let started = Instant::now();
    let found = connect(&tunnel).await;
    let took = started.elapsed();
    let switched = last();
    // La suite du scénario (coupure, changement de réseau) se joue dehors ;
    // chaque seconde, le chemin, et une nouvelle recherche si le direct est tombé.
    let mut path = String::new();
    for _ in 0..seconds {
        sleep(Duration::from_secs(1)).await;
        let direct = tunnel.direct_way().is_some();
        path.push(if direct { 'D' } else { 'r' });
        if !direct && found.is_ok() {
            let _ = connect(&tunnel).await;
        }
    }
    let end = last().saturating_sub(30);
    let after = latency(end.saturating_sub(60), end);
    let all = images.lock().unwrap();
    let (mut lost, mut stall, mut prev) = (0, 0.0f64, None::<Instant>);
    for n in first..end {
        match all.get(&n).and_then(|i| i.done) {
            Some((t, _)) => {
                if let Some(p) = prev {
                    stall = stall.max(t.saturating_duration_since(p).as_secs_f64() * 1000.0);
                }
                prev = Some(prev.map_or(t, |p| p.max(t)));
            }
            None => lost += 1,
        }
    }
    println!(
        "{}",
        serde_json::json!({
            "relais_par": transport, "direct": found.as_ref().map(|_| "oui".to_string()).unwrap_or_else(|e| e.clone()),
            "ouvert_en_s": (took.as_secs_f64() * 10.0).round() / 10.0, "latence_avant_ms": before, "latence_apres_ms": after,
            "arret_max_ms": stall.round(), "images": end.saturating_sub(first), "perdues": lost, "chemin": path, "a_la_bascule": switched - first,
        })
    );
    tunnel.direct_leave().await;
}

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "banc_direct relais|station|app <dossier> <adresse:port> [Mbit/s ou secondes]";
    let (role, dir, addr) = (a.first().expect(usage).clone(), PathBuf::from(a.get(1).expect(usage)), a.get(2).expect(usage).parse().expect(usage));
    let n = a.get(3).and_then(|n| n.parse().ok());
    match role.as_str() {
        "relais" => relay(dir, addr).await,
        "station" => station(dir, addr, n.unwrap_or(20)).await,
        "app" => app(dir, addr, u64::from(n.unwrap_or(5))).await,
        _ => panic!("{usage}"),
    }
}
