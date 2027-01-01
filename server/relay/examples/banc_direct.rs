//! Banc de la connexion directe dans de vrais réseaux (docs/connexion-directe.md,
//! « Banc ») : trois rôles, un par espace de noms Linux, avec les vrais sockets
//! et les vraies box du noyau. `tests/banc-reseaux.sh` les met en place.
//!
//! - `relais <dossier> <adresse:port>` : le vrai relais, certificat d'essai ;
//! - `station <dossier> <adresse:port> [kyber=<adresse:port>]` : le vrai agent ;
//!   sans `kyber`, une image à 60 par seconde à sa place ;
//! - `app <dossier> <adresse:port> <secondes>` : le vrai tunnel ; écrit une ligne
//!   JSON : le chemin, la latence avant et après, le plus long arrêt, les images perdues ;
//! - `pont <dossier> <adresse:port> <secondes> [direct=<après tant de secondes>]
//!   [debit=<kbit/s>] [essais=<recherches, au plus>]` : le vrai tunnel aussi, dont l'écoute locale (écrite dans
//!   `<dossier>/kyber`) sert à une autre app : celle de `tools/retard-reseau/reel`,
//!   avec le vrai transport de Kyber. Dit à chaque seconde par où passe l'image.
//!
//! - `tailles <dossier> <adresse:port>` : tout dans ce programme, sur la boucle locale : ce
//!   que le relais porte avec des paquets de 1350 octets (la limite qui tient sur les deux
//!   chemins) et avec les plus grands qu'il laisse passer.
//!
//! L'offre passe par un flux `kyber_tcp` : ici, pas d'Admin.

use std::collections::BTreeMap;
use std::io;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kybernow_relay::config::Config;
use kybernow_tunnel::client::{ClientConfig, Tunnel};
use kybernow_tunnel::direct::link::Way;
use kybernow_tunnel::direct::{Ask, Net, Offer, SystemNet};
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

/// Les sockets du système, avec deux libertés de banc : des recherches plus
/// rapprochées, et l'adresse IPv6 donnée telle quelle (dans un espace de noms,
/// elle n'est jamais temporaire).
#[derive(Debug)]
struct BenchNet;

impl Net for BenchNet {
    fn bind(&self, v6: bool) -> io::Result<Arc<dyn quinn::AsyncUdpSocket>> {
        SystemNet.bind(v6)
    }
    fn own_v6(&self) -> Option<Ipv6Addr> {
        let s = std::net::UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
        s.connect((Ipv6Addr::new(0x2a01, 0xe0a, 0xff, 0, 0, 0, 0, 1), 9)).ok()?;
        match s.local_addr().ok()?.ip() {
            IpAddr::V6(ip) if ip.segments()[0] == 0x2a01 => Some(ip),
            _ => None,
        }
    }
    fn mine(&self) -> Vec<IpAddr> {
        SystemNet.mine()
    }
    fn search_every(&self) -> Duration {
        Duration::from_millis(500)
    }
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

async fn station(dir: PathBuf, addr: SocketAddr, mbit: u32, kyber: Option<SocketAddr>) {
    let identity = Arc::new(StationIdentity::generate().unwrap());
    let (agent, mut incoming) = Agent::start(AgentConfig {
        relay: relay_addr(&dir, addr),
        identity: identity.clone(),
        admin_fp: format!("sha256:{}", ["ab"; 32].join(":")),
        version: "banc".into(),
        roots: None,
        force_tcp: false,
        browser_tls: false,
        net: Arc::new(BenchNet),
    });
    let agent = Arc::new(agent);
    std::fs::write(dir.join("station"), identity.id()).unwrap();
    let kyber = match kyber {
        Some(k) => k,
        None => picture(mbit).await,
    };
    while let Some(event) = incoming.recv().await {
        match event {
            Incoming::Flow(req) => req.accept("127.0.0.1:0".parse().unwrap(), kyber, true).unwrap(),
            Incoming::Stream { header, mut stream } if header.kind == StreamKind::KyberTcp => {
                let agent = agent.clone();
                tokio::spawn(async move {
                    let mut asked = String::new();
                    if stream.read_to_string(&mut asked).await.is_ok()
                        && let Ok(ask) = serde_json::from_str::<Ask>(&asked)
                    {
                        let answer = match agent.direct_offer(&header.client, "banc", "banc", header.ip, &ask) {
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

async fn connect(tunnel: &Tunnel, kbps: u32) -> Result<(), String> {
    let ask = tunnel.direct_ask().await.map_err(|e| e.to_string())?;
    let mut s = tunnel.open_stream(Service::KyberTcp).await.map_err(|e| e.to_string())?;
    s.write_all(serde_json::to_string(&ask).unwrap().as_bytes()).await.map_err(|e| e.to_string())?;
    s.shutdown().await.map_err(|e| e.to_string())?;
    let mut answer = String::new();
    s.read_to_string(&mut answer).await.map_err(|e| e.to_string())?;
    let offer: Offer = serde_json::from_str(&answer).map_err(|_| answer)?;
    tunnel.direct_connect(&offer, kbps).await.map(|_| ()).map_err(|e| e.to_string())
}

fn median(mut v: Vec<u64>) -> f64 {
    v.sort_unstable();
    v.get(v.len() / 2).map_or(f64::NAN, |us| *us as f64 / 1000.0)
}

async fn open(dir: &Path, addr: SocketAddr) -> Tunnel {
    let station = std::fs::read_to_string(dir.join("station")).expect("la Station d'abord");
    let cfg = ClientConfig { net: Arc::new(BenchNet), ..ClientConfig::new(relay_addr(dir, addr), station) };
    let tunnel = timeout(Duration::from_secs(12), Tunnel::open(cfg)).await.expect("tunnel : délai").expect("tunnel");
    tunnel.cap_packets();
    assert!(tunnel.wait_station(Duration::from_secs(8)).await, "Station absente");
    tunnel
}

/// Le tunnel seul, pour le vrai transport de Kyber dans une autre app.
async fn bridge(dir: PathBuf, addr: SocketAddr, seconds: u64, after: Option<u64>, kbps: u32, most: u32) {
    let tunnel = open(&dir, addr).await;
    let local = tunnel.listen_kyber(None).await.expect("écoute locale");
    std::fs::write(dir.join("kyber"), local.addr().to_string()).unwrap();
    let ended: Arc<Mutex<Vec<String>>> = Arc::default();
    let (mut path, mut said, mut tries) = (String::new(), Vec::new(), 0);
    for second in 0..seconds {
        let begun = Instant::now();
        let direct = tunnel.direct_way() == Some(Way::Direct);
        path.push(if direct { 'D' } else { 'r' });
        if !direct && tries < most && after.is_some_and(|a| second >= a) {
            tries += 1;
            said.push(format!("{second} s : {}", connect(&tunnel, kbps).await.err().unwrap_or_else(|| "direct".into())));
            // Combien de temps l'image y reste, au plus près.
            if let Some(mut way) = tunnel.direct_subscribe() {
                let since = Instant::now();
                let ended = ended.clone();
                tokio::spawn(async move {
                    let _ = way.wait_for(|w| *w != Way::Direct).await;
                    ended.lock().unwrap().push(format!("{second} s : quitté après {} ms", since.elapsed().as_millis()));
                });
            }
        }
        sleep(Duration::from_secs(1).saturating_sub(begun.elapsed())).await;
    }
    println!("{}", serde_json::json!({ "chemin": path, "essais": said, "quitte": *ended.lock().unwrap() }));
    tunnel.direct_leave().await;
}

async fn app(dir: PathBuf, addr: SocketAddr, seconds: u64) {
    let tunnel = open(&dir, addr).await;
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
    let found = connect(&tunnel, 20_000).await;
    let took = started.elapsed();
    let switched = last();
    // La suite du scénario (coupure, changement de réseau) se joue dehors ;
    // chaque seconde, le chemin, et une nouvelle recherche si le direct est tombé.
    let mut path = String::new();
    // Comme l'app : pas deux recherches coup sur coup.
    let mut tried = Instant::now();
    for _ in 0..seconds {
        sleep(Duration::from_secs(1)).await;
        let direct = tunnel.direct_way() == Some(Way::Direct);
        path.push(if direct { 'D' } else { 'r' });
        if !direct && found.is_ok() && tried.elapsed() > Duration::from_secs(4) {
            if let Err(e) = connect(&tunnel, 20_000).await {
                println!("pas de direct : {e}");
            }
            tried = Instant::now();
        }
    }
    let end = last().saturating_sub(30);
    let after = latency(end.saturating_sub(60), end);
    // Une copie : le verrou gardé pendant l'attente de la fin figeait la réception.
    let all = std::mem::take(&mut *images.lock().unwrap());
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
            "relais_par": transport, "relais_a_la_fin": tunnel.stats().transport.map(|t| t.as_str()), "direct": found.as_ref().map(|_| "oui".to_string()).unwrap_or_else(|e| e.clone()),
            "ouvert_en_s": (took.as_secs_f64() * 10.0).round() / 10.0, "latence_avant_ms": before, "latence_apres_ms": after,
            "arret_max_ms": stall.round(), "images": end.saturating_sub(first), "perdues": lost, "chemin": path, "a_la_bascule": switched - first,
        })
    );
    tunnel.direct_leave().await;
}

/// Envoie ce qu'on lui demande (`<octets> <Mbit/s> <secondes>`), en images, 60 fois par seconde.
async fn source() -> SocketAddr {
    let s = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let addr = s.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buf = [0u8; 2048];
        loop {
            let (n, to) = s.recv_from(&mut buf).await.unwrap();
            let ask: Vec<usize> = String::from_utf8_lossy(&buf[..n]).split(' ').map(|x| x.parse().unwrap()).collect();
            let s = s.clone();
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_micros(16_667));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                for _ in 0..ask[2] * 60 {
                    tick.tick().await;
                    let (at, mut left) = (micros(), ask[1] * 1_000_000 / 8 / 60);
                    while left > 0 {
                        let mut p = vec![0u8; ask[0].min(left.max(16))];
                        p[..8].copy_from_slice(&at.to_be_bytes());
                        left = left.saturating_sub(p.len());
                        let _ = s.send_to(&p, to).await;
                    }
                }
            });
        }
    });
    addr
}

async fn sizes(dir: PathBuf, addr: SocketAddr) {
    const SECONDS: u64 = 4;
    tokio::spawn(relay(dir.clone(), addr));
    sleep(Duration::from_millis(500)).await;
    tokio::spawn(station(dir.clone(), addr, 0, Some(source().await)));
    sleep(Duration::from_millis(1500)).await;
    let id = std::fs::read_to_string(dir.join("station")).unwrap();
    // Sans la limite : c'est elle que l'on mesure.
    let tunnel = Tunnel::open(ClientConfig { net: Arc::new(BenchNet), ..ClientConfig::new(relay_addr(&dir, addr), id) }).await.expect("tunnel");
    assert!(tunnel.wait_station(Duration::from_secs(8)).await, "Station absente");
    // QUIC cherche sa plus grande taille.
    sleep(Duration::from_secs(3)).await;
    for mbit in [20, 60, 150, 300] {
        for size in [1350, 1400, 1430, 1350, 1430] {
            let mut flow = tunnel.open_flow(tunnel.new_key()).await.expect("flux");
            flow.send(format!("{size} {mbit} {SECONDS}").as_bytes());
            let (mut bytes, mut packets, mut late) = (0u64, 0u64, Vec::new());
            let end = Instant::now() + Duration::from_secs(SECONDS) + Duration::from_millis(700);
            while let Ok(Some(p)) = timeout(end.saturating_duration_since(Instant::now()), flow.recv()).await {
                (bytes, packets) = (bytes + p.len() as u64, packets + 1);
                late.push(micros().saturating_sub(u64::from_be_bytes(p[..8].try_into().unwrap())));
            }
            late.sort_unstable();
            let at = |q: usize| late.get(late.len() * q / 100).map_or(0.0, |u| *u as f64 / 1000.0);
            println!("{mbit:>4} Mbit/s, paquets de {size} : reçu {:>6.1} Mbit/s ({:>5.1} %), {packets} paquets, retard {:.1} ms, p95 {:.1}", bytes as f64 * 8.0 / 1e6 / SECONDS as f64, bytes as f64 * 800.0 / 1e6 / (mbit as u64 * SECONDS) as f64, at(50), at(95));
        }
    }
}

/// Un réveil toutes les 5 ms, par un fil à part et par une tâche : ce qui tarde de
/// plus de 50 ms va dans `gel-<rôle>`. Les deux : la machine s'est figée ; la
/// tâche seule : le programme.
fn stalls(dir: &Path, role: &str) {
    let file = dir.join(format!("gel-{role}"));
    let _ = std::fs::write(&file, "");
    let note = move |who: &str, late: Duration| {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&file) {
            let _ = writeln!(f, "{who} {} ms à {}", late.as_millis(), micros() / 1000 % 1_000_000);
        }
    };
    let (every, much) = (Duration::from_millis(5), Duration::from_millis(50));
    let by_thread = note.clone();
    std::thread::spawn(move || {
        loop {
            let t = Instant::now();
            std::thread::sleep(every);
            let late = t.elapsed().saturating_sub(every);
            if late > much {
                by_thread("machine", late);
            }
        }
    });
    tokio::spawn(async move {
        loop {
            let t = Instant::now();
            sleep(every).await;
            let late = t.elapsed().saturating_sub(every);
            if late > much {
                note("tâche", late);
            }
        }
    });
}

#[tokio::main]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let usage = "banc_direct relais|station|app|pont|tailles <dossier> <adresse:port> [Mbit/s ou secondes] [clé=valeur…]";
    let word = |key: &str| a.iter().find_map(|x| x.strip_prefix(&format!("{key}=")).map(str::to_owned));
    let (role, dir, addr) = (a.first().expect(usage).clone(), PathBuf::from(a.get(1).expect(usage)), a.get(2).expect(usage).parse().expect(usage));
    let n = a.get(3).and_then(|n| n.parse().ok());
    stalls(&dir, &role);
    match role.as_str() {
        "relais" => relay(dir, addr).await,
        "station" => station(dir, addr, n.unwrap_or(20), word("kyber").map(|k| k.parse().expect(usage))).await,
        "pont" => bridge(dir, addr, u64::from(n.unwrap_or(45)), word("direct").map(|d| d.parse().expect(usage)), word("debit").map_or(20_000, |d| d.parse().expect(usage)), word("essais").map_or(6, |d| d.parse().expect(usage))).await,
        "tailles" => sizes(dir, addr).await,
        "app" => app(dir, addr, u64::from(n.unwrap_or(5))).await,
        _ => panic!("{usage}"),
    }
}
