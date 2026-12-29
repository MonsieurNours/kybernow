//! Ce que voit le QUIC de Kyber quand le tunnel change de chemin sous lui
//! (docs/connexion-directe.md, « Changer de chemin »).
//!
//!     cargo run -- <cas>        un cas ; sans argument, la liste
//!
//! Un QUIC réglé comme celui de Kyber (quinn 0.11.9, quinn-proto 0.11.18,
//! Cubic, réglages d'origine, image en datagrammes à 60 par seconde) passe par
//! un faux tunnel : deux chemins, chacun son retard, ses pertes et son débit.
//!
//! **Ce que ceci ne simule pas** : QUIC dans QUIC (le vrai tunnel), la
//! correction d'erreurs et la reprise après perte de Kyber, le débit
//! automatique de l'app, le son, les commandes, la gigue. Les cas de bout en
//! bout sont dans `server/relay/tests/direct.rs` et `banc-reseaux.sh`.

use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::sync::mpsc;

#[derive(Clone, Copy, Debug)]
struct Way {
    /// Aller simple.
    ms: f64,
    loss: f64,
    /// Débit du chemin (Mbit/s, 0 : sans limite) et 50 ms de file.
    mbit: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hold {
    None,
    Fixed(f64),
    /// L'écart mesuré entre les chemins, la moitié en plus, et 20 ms.
    Gap,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Move {
    /// Du relais au direct.
    ToDirect,
    /// Du direct au relais, voulu.
    ToRelay,
    /// Le direct se tait ; le tunnel s'en aperçoit après l'aller-retour et 100 ms.
    Dies,
}

#[derive(Clone, Debug)]
struct Case {
    relay: Way,
    direct: Way,
    mbit: f64,
    what: Move,
    hold: Hold,
    /// Secondes sur le premier chemin.
    before: f64,
    /// Débit après le passage : part du débit, puis remontée de 20 % par seconde.
    lower: f64,
    /// Baisse demandée cette durée avant un passage voulu.
    ahead_ms: u64,
    /// Renvoi de ce qui n'est pas confirmé : images au plus (0 : rien), étalées.
    resend: usize,
    /// BBR à la place de Cubic dans Kyber (il faudrait un correctif).
    bbr: bool,
}

struct Net {
    t0: Instant,
    case: Case,
    at: Duration,
}

impl Net {
    fn dead(&self) -> Duration {
        Duration::from_secs_f64((2.0 * self.case.direct.ms + 100.0) / 1000.0)
    }

    /// Le chemin d'un paquet envoyé maintenant ; `None` : perdu dans le trou.
    fn way(&self) -> Option<(Way, bool)> {
        let e = self.t0.elapsed();
        let (first, then) = match self.case.what {
            Move::ToDirect => ((self.case.relay, false), (self.case.direct, true)),
            _ => ((self.case.direct, true), (self.case.relay, false)),
        };
        if e < self.at {
            Some(first)
        } else if self.case.what == Move::Dies && e < self.at + self.dead() {
            None
        } else {
            Some(then)
        }
    }

    fn hold(&self) -> Duration {
        let gap = (self.case.relay.ms - self.case.direct.ms).max(0.0);
        Duration::from_secs_f64(match self.case.hold {
            Hold::None => 0.0,
            Hold::Fixed(ms) => ms,
            Hold::Gap => gap * 1.5 + 20.0,
        } / 1000.0)
    }
}

fn random(seed: &AtomicU64) -> f64 {
    // xorshift : les essais n'ont pas besoin de mieux.
    let mut x = seed.load(Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    seed.store(x, Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// Un sens du tunnel : chaque paquet part à son heure, dans l'ordre d'arrivée.
async fn carry(net: Arc<Net>, mut rx: mpsc::UnboundedReceiver<Vec<u8>>, down: bool, out: impl Fn(Vec<u8>) + Send + 'static) {
    let seed = AtomicU64::new(0x9e37_79b9_7f4a_7c15 ^ u64::from(std::process::id()) ^ u64::from(down) << 40);
    let mut due: BTreeMap<(Instant, u64), Vec<u8>> = BTreeMap::new();
    let mut n = 0u64;
    // La file de chaque chemin (bridé), et le dernier paquet de l'ancien.
    let mut free = [Instant::now(); 2];
    let mut last_old = Instant::now();
    let mut lost_in_hole: VecDeque<Vec<u8>> = VecDeque::new();
    let mut resent = false;
    loop {
        let next = due.keys().next().map(|k| k.0);
        tokio::select! {
            biased;
            _ = async { tokio::time::sleep_until(next.expect("une heure").into()).await }, if next.is_some() => {
                while let Some(e) = due.first_entry() {
                    if e.key().0 > Instant::now() { break; }
                    out(e.remove());
                }
            }
            p = rx.recv() => {
                let Some(p) = p else { return };
                let now = Instant::now();
                let after = net.t0.elapsed() >= net.at;
                let Some((way, direct)) = net.way() else {
                    lost_in_hole.push_back(p);
                    continue;
                };
                if net.case.what == Move::Dies && after && !resent {
                    resent = true;
                    // Les dernières images, étalées sur 20 ms par image.
                    let per_image = (net.case.mbit * 1e6 / 8.0 / 60.0 / 1200.0).ceil() as usize;
                    let keep = net.case.resend * per_image;
                    let skip = lost_in_hole.len().saturating_sub(keep);
                    for (i, old) in lost_in_hole.drain(..).skip(skip).enumerate() {
                        n += 1;
                        let spread = Duration::from_secs_f64(i as f64 / per_image as f64 * 0.005);
                        due.insert((now + Duration::from_secs_f64(way.ms / 1000.0) + spread, n), old);
                    }
                }
                if random(&seed) < way.loss { continue; }
                let mut start = now;
                if way.mbit > 0.0 && down {
                    let f = &mut free[usize::from(direct)];
                    start = (*f).max(now);
                    if start.duration_since(now) > Duration::from_millis(50) { continue; }
                    *f = start + Duration::from_secs_f64(p.len() as f64 * 8.0 / (way.mbit * 1e6));
                }
                let mut t = start + Duration::from_secs_f64(way.ms / 1000.0);
                if after && net.case.what == Move::ToDirect {
                    // Retenu jusqu'au dernier paquet de l'ancien chemin, ou l'attente au plus.
                    let limit = net.t0 + net.at + Duration::from_secs_f64(way.ms / 1000.0) + net.hold();
                    t = t.max(last_old.min(limit));
                } else if !after {
                    last_old = last_old.max(t);
                }
                n += 1;
                due.insert((t, n), p);
            }
        }
    }
}

#[derive(Default)]
struct Image {
    got: u16,
    total: u16,
    sent: f64,
    done: Option<f64>,
}

async fn run(name: &str, case: Case) {
    let ck = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    let cert = rustls::pki_types::CertificateDer::from(ck.cert.der().to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ck.key_pair.serialize_der().into());
    let mut tr = quinn::TransportConfig::default();
    tr.keep_alive_interval(Some(Duration::from_secs(5)));
    tr.datagram_receive_buffer_size(Some(8 << 20));
    // 100 ms de file, les plus anciens jetés : ce que vise le correctif de la
    // Station. Celle de Kyber aujourd'hui tient 8 Mio (`8 << 20`).
    tr.datagram_send_buffer_size((case.mbit * 1e6 / 8.0 / 10.0) as usize);
    if case.bbr {
        tr.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
    }
    let tr = Arc::new(tr);
    let mut sc = quinn::ServerConfig::with_single_cert(vec![cert.clone()], key).unwrap();
    sc.transport_config(tr.clone());
    let server = quinn::Endpoint::server(sc, "127.0.0.1:0".parse().unwrap()).unwrap();
    let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let port = server.local_addr().unwrap().port();
    let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    back.connect(("127.0.0.1", port)).await.unwrap();
    let at = Duration::from_secs_f64(case.before);
    let to = front.local_addr().unwrap();
    let net = Arc::new(Net { t0: Instant::now(), case: case.clone(), at });
    let peer: Arc<Mutex<Option<SocketAddr>>> = Arc::default();
    let (up, up_rx) = mpsc::unbounded_channel();
    let (down, down_rx) = mpsc::unbounded_channel();
    tokio::spawn({
        let (f, p) = (front.clone(), peer.clone());
        async move {
            let mut buf = vec![0; 65536];
            while let Ok((n, from)) = f.recv_from(&mut buf).await {
                *p.lock().unwrap() = Some(from);
                let _ = up.send(buf[..n].to_vec());
            }
        }
    });
    tokio::spawn({
        let b = back.clone();
        async move {
            let mut buf = vec![0; 65536];
            while let Ok(n) = b.recv(&mut buf).await {
                let _ = down.send(buf[..n].to_vec());
            }
        }
    });
    tokio::spawn(carry(net.clone(), up_rx, false, {
        let b = back.clone();
        move |p| {
            let _ = b.try_send(&p);
        }
    }));
    tokio::spawn(carry(net.clone(), down_rx, true, move |p| { if let Some(to) = *peer.lock().unwrap() { let _ = front.try_send_to(&p, to); } }));
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert).unwrap();
    let mut cc = quinn::ClientConfig::with_root_certificates(Arc::new(roots)).unwrap();
    cc.transport_config(tr);
    let client = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
    let accept = tokio::spawn(async move { server.accept().await.unwrap().await.unwrap() });
    let c = client.connect_with(cc, to, "localhost").unwrap().await.unwrap();
    let s = accept.await.unwrap();
    let base = net.t0;
    let end = at + Duration::from_secs(8);
    let images: Arc<Mutex<BTreeMap<u32, Image>>> = Arc::default();
    tokio::spawn({
        let (c, images) = (c.clone(), images.clone());
        async move {
            while let Ok(d) = c.read_datagram().await {
                let n = u32::from_be_bytes(d[0..4].try_into().unwrap());
                let mut all = images.lock().unwrap();
                let i = all.entry(n).or_default();
                i.total = u16::from_be_bytes(d[4..6].try_into().unwrap());
                i.sent = f64::from_be_bytes(d[6..14].try_into().unwrap());
                i.got += 1;
                if i.got == i.total {
                    i.done = Some(base.elapsed().as_secs_f64());
                }
            }
        }
    });
    // L'image : 60 par seconde, au débit demandé, baissé au passage s'il le faut.
    let mut tick = tokio::time::interval(Duration::from_micros(16_667));
    let (mut n, mut window) = (0u32, (0u64, 0u64));
    let mut sent = Vec::new();
    while net.t0.elapsed() < end {
        tick.tick().await;
        let t = base.elapsed();
        let from = match case.what {
            Move::ToRelay => at.saturating_sub(Duration::from_millis(case.ahead_ms)),
            Move::Dies => at + net.dead(),
            Move::ToDirect => at,
        };
        if t < from {
            window.0 = s.stats().path.cwnd;
        } else if window.1 == 0 && t > from + Duration::from_secs(4) {
            window.1 = s.stats().path.cwnd;
        }
        let mbit = if t < from { case.mbit } else { (case.mbit * case.lower * 1.2f64.powf((t - from).as_secs_f64())).min(case.mbit) };
        let room = s.max_datagram_size().unwrap() - 14;
        let total = ((mbit * 1e6 / 8.0 / 60.0) as usize).div_ceil(room) as u16;
        for _ in 0..total {
            let mut b = vec![0u8; room + 14];
            b[0..4].copy_from_slice(&n.to_be_bytes());
            b[4..6].copy_from_slice(&total.to_be_bytes());
            b[6..14].copy_from_slice(&t.as_secs_f64().to_be_bytes());
            let _ = s.send_datagram(b.into());
        }
        sent.push(t.as_secs_f64());
        n += 1;
    }
    tokio::time::sleep(Duration::from_millis(400)).await;
    // Avant : les deux dernières secondes. Après : jusqu'à la fin.
    let all = images.lock().unwrap();
    let at = at.as_secs_f64();
    let done = |i: usize| all.get(&(i as u32)).and_then(|i| i.done);
    let ordinary = 2.0 * case.relay.ms.max(case.direct.ms) / 1000.0 + 0.1;
    let (mut before, mut lost, mut late, mut last_bad, mut stall, mut prev) = (0, 0, 0, None::<f64>, 0.0f64, None::<f64>);
    for (i, t) in sent.iter().enumerate() {
        if *t < at - 2.0 {
            continue;
        }
        match done(i) {
            Some(d) => {
                if let Some(p) = prev
                    && *t > at - 0.2
                    && *t < at + 1.0
                {
                    stall = stall.max(d - p);
                }
                prev = Some(prev.map_or(d, |p| p.max(d)));
                if *t >= at && d - t > ordinary {
                    late += 1;
                    last_bad = Some(*t);
                }
            }
            None if *t < at - 0.1 => before += 1,
            None => {
                lost += 1;
                last_bad = Some(*t);
            }
        }
    }
    let settled = last_bad.map_or(0.0, |t| (t - at).max(0.0));
    println!(
        "{name:<34} | arrêt {:>4.0} ms | perdues avant {before:>3}, après {lost:>3}, en retard {late:>3} | stable après {settled:>4.1} s{} | baisses de Cubic {:>3} | fenêtre {:>5} → {:>5} Kio",
        stall * 1000.0,
        if settled > 7.5 { " (jamais)" } else { "" },
        s.stats().path.congestion_events,
        window.0 / 1024,
        window.1 / 1024
    );
    c.close(0u32.into(), b"");
}

fn cases() -> Vec<(String, Case)> {
    let relay = |ms| Way { ms, loss: 0.0, mbit: 0.0 };
    let direct = |loss| Way { ms: 7.0, loss, mbit: 0.0 };
    let base = Case { relay: relay(45.0), direct: direct(0.0), mbit: 20.0, what: Move::ToDirect, hold: Hold::Gap, before: 3.0, lower: 1.0, ahead_ms: 0, resend: 3, bbr: false };
    let mut out: Vec<(String, Case)> = Vec::new();
    // Vers le direct : l'attente, selon la distance du relais.
    for ms in [20.0, 45.0, 90.0] {
        for (n, hold) in [("sans", Hold::None), ("60ms", Hold::Fixed(60.0)), ("ecart", Hold::Gap)] {
            for mbit in [20.0, 60.0] {
                out.push((format!("aller-{ms}ms-{n}-{mbit}"), Case { relay: relay(ms), hold, mbit, ..base.clone() }));
            }
        }
    }
    // Retour voulu, après un direct qui perd : avec ou sans baisse d'avance.
    for loss in [0.0, 0.0005, 0.001, 0.005] {
        for (n, lower, ahead_ms) in [("net", 1.0, 0), ("baisse", 0.35, 0), ("avance", 0.35, 300)] {
            for mbit in [20.0, 60.0] {
                let what = Move::ToRelay;
                out.push((format!("retour-{}%-{n}-{mbit}", loss * 100.0), Case { direct: direct(loss), what, lower, ahead_ms, mbit, before: 10.0, ..base.clone() }));
            }
        }
    }
    // Le même, quand la règle « il perd » a fait partir au bout de 2 s.
    for (n, lower) in [("net", 1.0), ("baisse", 0.35)] {
        for mbit in [20.0, 60.0] {
            out.push((format!("retour-vite-0.1%-{n}-{mbit}"), Case { direct: direct(0.001), what: Move::ToRelay, lower, ahead_ms: 200, mbit, before: 2.5, ..base.clone() }));
        }
    }
    // Chute : ce que coûte le renvoi, et la baisse.
    for (n, resend, lower) in [("rien", 0, 1.0), ("renvoi3", 3, 1.0), ("renvoi3-baisse", 3, 0.35), ("renvoitout", 60, 1.0)] {
        for (ms, mbit) in [(24.0, 20.0), (24.0, 60.0), (45.0, 20.0), (45.0, 60.0)] {
            out.push((format!("chute-{ms}ms-{n}-{mbit}"), Case { relay: relay(ms), what: Move::Dies, resend, lower, mbit, before: 4.0, ..base.clone() }));
        }
    }
    // La référence : le relais seul, avec ces pertes, sans rien changer.
    for (ms, loss) in [(24.0, 0.0005), (24.0, 0.001), (45.0, 0.0005), (45.0, 0.001)] {
        for bbr in [false, true] {
            for mbit in [20.0, 60.0] {
                let way = Way { ms, loss, mbit: 0.0 };
                let cc = if bbr { "bbr" } else { "cubic" };
                out.push((format!("relais-seul-{ms}ms-{}%-{cc}-{mbit}", loss * 100.0), Case { relay: way, direct: way, before: 10.0, bbr, mbit, ..base.clone() }));
            }
        }
    }
    // Le même retour, avec BBR.
    for loss in [0.0005, 0.001, 0.005] {
        for mbit in [20.0, 60.0] {
            out.push((format!("retour-bbr-{}%-{mbit}", loss * 100.0), Case { direct: direct(loss), what: Move::ToRelay, bbr: true, mbit, before: 10.0, ..base.clone() }));
        }
    }
    // Un direct plus court, mais bridé sous le débit de l'image.
    out.push(("bride-15-pour-20".into(), Case { direct: Way { ms: 7.0, loss: 0.0, mbit: 15.0 }, ..base.clone() }));
    out
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    for (name, case) in cases() {
        if wanted.is_empty() {
            println!("{name}");
        } else if wanted.iter().any(|w| name.starts_with(w.as_str())) {
            run(&name, case).await;
        }
    }
}
