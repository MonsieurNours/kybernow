//! Les mouvements d'une manette retardent-ils ses touches sur le réseau ?
//! (docs/dualsense.md, « Latence »)
//!
//!   cargo run --release -p kybernow-core --example touches_et_mouvements
//!
//! Kyber envoie toutes les entrées sur un seul flux QUIC, dans l'ordre : un
//! paquet perdu y retient ceux qui le suivent jusqu'à sa réémission. Ce banc
//! joue ce flux (quinn, comme Kyber) à travers un faux réseau qui retarde et
//! perd des paquets, et mesure l'attente de chaque touche : seules ; avec 250
//! mouvements par seconde sur le même flux ; avec les mouvements sur un flux à
//! part. Une trentaine de secondes, aucune manette ni Station.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use quinn::rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use tokio::net::UdpSocket;

const RUN: Duration = Duration::from_secs(28);
/// Taille d'une touche et d'un mouvement, en-tête de Kyber compris.
const BUTTON: usize = 3 + 7;
const MOTION: usize = 3 + 21;

#[derive(Clone, Copy, PartialEq)]
enum Motions {
    None,
    SameStream,
    OwnStream,
}

/// Un relais UDP qui retarde de `delay` et perd `loss` paquets sur mille, dans
/// chaque sens.
async fn network(server: SocketAddr, delay: Duration, loss: u32, seed: u64) -> SocketAddr {
    let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let addr = front.local_addr().unwrap();
    tokio::spawn(async move {
        let mut dice = seed | 1;
        let mut lost = move || {
            // xorshift : le même tirage d'un essai à l'autre.
            dice ^= dice << 13;
            dice ^= dice >> 7;
            dice ^= dice << 17;
            dice % 1000 < u64::from(loss)
        };
        let mut client: Option<SocketAddr> = None;
        let (mut a, mut b) = ([0u8; 2048], [0u8; 2048]);
        loop {
            let (data, socket, to) = tokio::select! {
                r = front.recv_from(&mut a) => {
                    let Ok((n, from)) = r else { continue };
                    client = Some(from);
                    (a[..n].to_vec(), back.clone(), Some(server))
                }
                r = back.recv_from(&mut b) => {
                    let Ok((n, _)) = r else { continue };
                    (b[..n].to_vec(), front.clone(), client)
                }
            };
            let Some(to) = to.filter(|_| !lost()) else { continue };
            let at = tokio::time::Instant::now() + delay;
            tokio::spawn(async move {
                tokio::time::sleep_until(at).await;
                let _ = socket.send_to(&data, to).await;
            });
        }
    });
    addr
}

/// L'attente de chaque touche, en millisecondes, le trajet compris.
async fn run(delay: Duration, loss: u32, motions: Motions) -> Vec<f64> {
    let cert = rcgen::generate_simple_self_signed(vec!["banc".into()]).unwrap();
    let der = CertificateDer::from(cert.cert);
    let key = PrivatePkcs8KeyDer::from(cert.key_pair.serialize_der());
    let config = quinn::ServerConfig::with_single_cert(vec![der.clone()], key.into()).unwrap();
    let server = quinn::Endpoint::server(config, "127.0.0.1:0".parse().unwrap()).unwrap();
    let relay = network(server.local_addr().unwrap(), delay, loss, 0x9e37_79b9_7f4a_7c15 ^ u64::from(loss)).await;
    let mut roots = quinn::rustls::RootCertStore::empty();
    roots.add(der).unwrap();
    let mut client = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    client.set_default_client_config(quinn::ClientConfig::with_root_certificates(Arc::new(roots)).unwrap());

    let start = Instant::now();
    let reader = tokio::spawn(async move {
        let conn = server.accept().await.unwrap().await.unwrap();
        let mut waits = Vec::new();
        // Le premier flux porte les touches.
        let mut stream = conn.accept_uni().await.unwrap();
        let other = conn.clone();
        tokio::spawn(async move {
            while let Ok(mut s) = other.accept_uni().await {
                let _ = s.read_to_end(usize::MAX).await;
            }
        });
        let mut head = [0u8; 9];
        while stream.read_exact(&mut head).await.is_ok() {
            let mut rest = vec![0u8; usize::from(head[0]) - head.len()];
            if stream.read_exact(&mut rest).await.is_err() {
                break;
            }
            if usize::from(head[0]) == BUTTON {
                let sent = u64::from_le_bytes(head[1..9].try_into().unwrap());
                waits.push((start.elapsed().as_nanos() as u64 - sent) as f64 / 1e6);
            }
        }
        waits
    });

    let conn = client.connect(relay, "banc").unwrap().await.unwrap();
    let mut stream = conn.open_uni().await.unwrap();
    let packet = |size: usize| {
        let mut p = vec![0u8; size];
        p[0] = size as u8;
        p[1..9].copy_from_slice(&(start.elapsed().as_nanos() as u64).to_le_bytes());
        p
    };
    stream.write_all(&packet(BUTTON)).await.unwrap();
    let mut own = conn.open_uni().await.unwrap();
    let mut tick = tokio::time::interval(Duration::from_millis(4));
    let (began, mut i) = (Instant::now(), 0u32);
    while began.elapsed() < RUN {
        tick.tick().await;
        i += 1;
        match motions {
            Motions::None => {}
            Motions::SameStream => stream.write_all(&packet(MOTION)).await.unwrap(),
            Motions::OwnStream => own.write_all(&packet(MOTION)).await.unwrap(),
        }
        // Une touche toutes les 36 ms.
        if i % 9 == 0 {
            stream.write_all(&packet(BUTTON)).await.unwrap();
        }
    }
    stream.finish().unwrap();
    let _ = own.finish();
    tokio::time::sleep(Duration::from_millis(500)).await;
    conn.close(0u32.into(), b"");
    let mut waits = reader.await.unwrap();
    waits.sort_by(f64::total_cmp);
    waits
}

#[tokio::main]
async fn main() {
    let _ = quinn::rustls::crypto::ring::default_provider().install_default();
    println!("{:<28} {:<24} {:>8} {:>8} {:>8} {:>8}", "réseau (aller, pertes)", "mouvements", "médiane", "95 %", "99 %", "pire");
    let mut runs = Vec::new();
    for (ms, loss) in [(2u64, 0u32), (2, 10), (2, 30), (15, 0), (15, 10), (15, 30)] {
        for (motions, name) in [(Motions::None, "aucun"), (Motions::SameStream, "250/s, même flux"), (Motions::OwnStream, "250/s, flux à part")] {
            runs.push((ms, loss, name, tokio::spawn(run(Duration::from_millis(ms), loss, motions))));
        }
    }
    for (ms, loss, name, task) in runs {
        let w = task.await.unwrap();
        let at = |q: f64| w[((w.len() - 1) as f64 * q) as usize];
        println!("{:<28} {name:<24} {:>8.1} {:>8.1} {:>8.1} {:>8.1}", format!("{ms} ms, {} %", f64::from(loss) / 10.0), at(0.5), at(0.95), at(0.99), at(1.0));
    }
}
