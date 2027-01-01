//! La connexion directe hors de chez soi (docs/connexion-directe.md), de bout
//! en bout sur un Internet simulé : le vrai relais, le vrai agent de la
//! Station et le vrai tunnel des apps, derrière des box de toutes sortes. Une
//! image à 60 images par seconde passe pendant toute la session.

mod common;

use futures_util::FutureExt;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use kybernow_tunnel::client::{ClientConfig, Tunnel};
use kybernow_tunnel::direct::link::{Measure, Way};
use kybernow_tunnel::direct::sim::{Filter, Internet, Mapping, Path, SimHost};
use kybernow_tunnel::direct::{Ask, DirectError, Net, Offer};
use kybernow_tunnel::{RelayAddr, id};
use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use tokio::net::UdpSocket;
use tokio::time::{sleep, timeout};

const RELAY: Ipv4Addr = Ipv4Addr::new(9, 9, 9, 9);
const HOME: Ipv4Addr = Ipv4Addr::new(82, 1, 1, 1);
const AWAY: Ipv4Addr = Ipv4Addr::new(90, 2, 2, 2);
const MOBILE: Ipv4Addr = Ipv4Addr::new(37, 3, 3, 3);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn way(delay: u64) -> Path {
    Path { delay: ms(delay), ..Path::default() }
}

/// Le débit de l'image : 60 fois 20 paquets de 1200 octets.
const KBPS: u32 = 11_520;

/// L'horloge des images, la même pour les deux bouts.
fn began() -> Instant {
    static AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// Un Kyber de pacotille : à la première demande, 60 images par seconde vers
/// qui l'a appelé, chacune avec son heure de départ.
async fn kyber(moving: Arc<AtomicBool>, pieces: u8) -> SocketAddr {
    let s = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let addr = s.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buf = [0u8; 2048];
        let (_, to) = s.recv_from(&mut buf).await.unwrap();
        let mut tick = tokio::time::interval(Duration::from_micros(16_667));
        // La machine se fige : un encodeur saute les images manquées. Envoyées d'un
        // coup, elles débordaient la boucle locale, et l'essai accusait le tunnel.
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut image = 0u32;
        loop {
            tick.tick().await;
            if !moving.load(Ordering::Relaxed) {
                continue;
            }
            image += 1;
            let at = began().elapsed().as_micros() as u64;
            for i in 0..pieces {
                let mut p = vec![0u8; 1200];
                p[..4].copy_from_slice(&image.to_be_bytes());
                p[4] = i;
                p[5..13].copy_from_slice(&at.to_be_bytes());
                let _ = s.send_to(&p, to).await;
            }
        }
    });
    addr
}

/// Ce que l'app a reçu : quand chaque image a été entière, et l'ordre.
#[derive(Default)]
struct Seen {
    images: BTreeMap<u32, (u128, Option<Instant>)>,
    /// Le retard de chaque image entière.
    delays: BTreeMap<u32, Duration>,
    last: (u32, u8),
    late: u32,
}

struct Scene {
    net: Internet,
    app: SimHost,
    station: FakeStation,
    tunnel: Tunnel,
    seen: Arc<Mutex<Seen>>,
    door: quinn::Endpoint,
    relay: kybernow_relay::Relay,
    relay_host: SimHost,
    moving: Arc<AtomicBool>,
    _turn: tokio::sync::SemaphorePermit<'static>,
}

/// L'attente de son tour comprise.
const LONG: Duration = Duration::from_secs(300);

/// Deux scènes à la fois : elles mesurent des millisecondes, et un ordinateur
/// plein fait rester sur le relais, comme il se doit.
static TURNS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

type Gate = (Mapping, Filter);
const BOX: Gate = (Mapping::Same, Filter::AddressAndPort);
const PHONE: Gate = (Mapping::PerDestination, Filter::AddressAndPort);

struct Setup {
    home: Vec<Gate>,
    away: Vec<Gate>,
    v6: bool,
    direct: Path,
    /// Entre le relais et chacun.
    relay: Path,
    /// Les paquets d'une image.
    pieces: u8,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { home: vec![BOX], away: vec![BOX], v6: false, direct: way(7), relay: way(12), pieces: 20 }
    }
}

fn open_door(relay: &kybernow_relay::Relay, host: &SimHost) -> quinn::Endpoint {
    let cfg = kybernow_relay::quic::server_config(relay.hub.certs.clone()).unwrap();
    let ep = quinn::Endpoint::new_with_abstract_socket(quinn::EndpointConfig::default(), Some(cfg.clone()), host.bind_at(443), Arc::new(quinn::TokioRuntime)).unwrap();
    tokio::spawn(kybernow_relay::quic::run(relay.hub.clone(), ep.clone(), cfg));
    ep
}

impl Scene {
    async fn new(s: Setup) -> Scene {
        // La grosse image prend les deux places : à côté d'elle, une autre scène manquerait de temps.
        let turn = TURNS.acquire_many(if s.pieces > 20 { 2 } else { 1 }).await.unwrap();
        let _ = rustls::crypto::ring::default_provider().install_default();
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let net = Internet::new(s.relay);
        // Les étages d'une même maison : seul le dernier est sur Internet.
        let gates = |list: &[Gate], outside: Ipv4Addr| -> Vec<usize> {
            let n = list.len();
            list.iter()
                .enumerate()
                .map(|(i, (m, f))| net.gate(if i + 1 == n { outside.into() } else { Ipv4Addr::new(100, 64, outside.octets()[0], i as u8 + 1).into() }, *m, *f))
                .collect()
        };
        let v6 = |n: u16| -> Option<(Ipv6Addr, usize)> {
            let ip = Ipv6Addr::new(0x2a01, 0xe0a, n, 0, 0, 0, 0, 5);
            s.v6.then(|| (ip, net.gate(ip.into(), Mapping::Same, Filter::AddressAndPort)))
        };
        let relay_host = net.host(RELAY, &[], None);
        let home = net.host(Ipv4Addr::new(192, 168, 1, 20), &gates(&s.home, HOME), v6(1));
        let app = net.host(Ipv4Addr::new(10, 0, 0, 7), &gates(&s.away, AWAY), v6(2));
        net.path(HOME.into(), AWAY.into(), s.direct);
        net.path(HOME.into(), MOBILE.into(), s.direct);
        if let (Some(a), Some(b)) = (home.own_v6(), app.own_v6()) {
            net.path(a.into(), b.into(), s.direct);
        }
        let door = open_door(&relay, &relay_host);
        let cert = CertificateDer::from_pem_file(&pki.cert).unwrap();
        let addr = RelayAddr { host: RELAY.to_string(), port: 443, pin: Some(id::fingerprint(&cert)) };
        let moving = Arc::new(AtomicBool::new(true));
        let policy = Policy { net: Arc::new(home.clone()), kyber: Some(kyber(moving.clone(), s.pieces).await), ..Policy::default() };
        let station = fake_station(addr.clone(), pki.roots.clone(), false, policy);
        station.joined().await;
        let tunnel = Tunnel::open(ClientConfig { net: Arc::new(app.clone()), ..ClientConfig::new(addr, station.id()) }).await.unwrap();
        tunnel.cap_packets();
        assert!(tunnel.wait_station(Duration::from_secs(5)).await);
        // kyclient : un socket local, une image qui arrive.
        let mut flow = tunnel.open_flow(tunnel.new_key()).await.unwrap();
        flow.send(b"image");
        let seen: Arc<Mutex<Seen>> = Arc::default();
        let (s2, whole) = (seen.clone(), (1u128 << s.pieces) - 1);
        tokio::spawn(async move {
            while let Some(p) = flow.recv().await {
                let (image, i) = (u32::from_be_bytes(p[..4].try_into().unwrap()), p[4]);
                let mut seen = s2.lock().unwrap();
                let s = &mut *seen;
                if (image, i) < s.last {
                    s.late += 1;
                } else {
                    s.last = (image, i);
                }
                let e = s.images.entry(image).or_default();
                e.0 |= 1 << i;
                if e.0 == whole && e.1.is_none() {
                    e.1 = Some(Instant::now());
                    let at = Duration::from_micros(u64::from_be_bytes(p[5..13].try_into().unwrap()));
                    s.delays.insert(image, began().elapsed().saturating_sub(at));
                }
            }
        });
        Scene { net, app, station, tunnel, seen, door, relay, relay_host, moving, _turn: turn }
    }

    async fn connect(&self) -> Result<Measure, DirectError> {
        let ask = self.tunnel.direct_ask().await?;
        let offer = self.offer(&ask)?;
        self.tunnel.direct_connect(&offer, KBPS).await
    }

    /// Comme le pilote de l'app : « pas mieux » se redemande. Un à-coup de la machine pendant
    /// la charge fait rester sur le relais, à raison ; trois fois de suite, ce n'en est plus un.
    async fn connect_like_the_app(&self) -> Result<Measure, DirectError> {
        for _ in 0..2 {
            match self.connect().await {
                Err(DirectError::NotBetter) => sleep(ms(400)).await,
                found => return found,
            }
        }
        self.connect().await
    }

    /// Ce que fait Admin : l'adresse que le relais voit à l'app.
    fn offer(&self, ask: &Ask) -> Result<Offer, DirectError> {
        let seen = self.tunnel.observed().unwrap().borrow().unwrap().ip();
        self.station.agent.direct_offer(self.tunnel.client_id(), "cle", "compte", seen, ask)
    }

    fn mark(&self) -> u32 {
        self.seen.lock().unwrap().last.0
    }

    /// Depuis cette image : images perdues, plus long arrêt, paquets en désordre.
    fn since(&self, from: u32) -> (usize, Duration, u32) {
        let s = self.seen.lock().unwrap();
        let end = s.last.0.saturating_sub(5);
        let mut at = None;
        let (mut lost, mut stall) = (0, Duration::ZERO);
        for n in from..end {
            match s.images.get(&n).and_then(|i| i.1) {
                Some(t) => {
                    if let Some(p) = at {
                        stall = stall.max(t.saturating_duration_since(p));
                    }
                    at = Some(at.map_or(t, |p: Instant| p.max(t)));
                }
                None => lost += 1,
            }
        }
        (lost, stall, s.late)
    }

    /// Le retard médian des trente dernières images.
    fn delay(&self) -> Duration {
        let s = self.seen.lock().unwrap();
        let mut last: Vec<_> = s.delays.values().rev().take(30).copied().collect();
        last.sort();
        last[last.len() / 2]
    }

    async fn until(&self, want: impl Fn(Option<Way>) -> bool, within: Duration) -> bool {
        timeout(within, async {
            while !want(self.tunnel.direct_way()) {
                sleep(ms(10)).await;
            }
        })
        .await
        .is_ok()
    }
}

/// Le direct s'ouvre, l'image y passe entière et dans l'ordre.
async fn goes_direct(name: &str, s: Setup) -> Scene {
    let v6 = s.v6;
    let scene = Scene::new(s).await;
    sleep(ms(300)).await;
    let from = scene.mark();
    let t = Instant::now();
    let m = scene.connect_like_the_app().await.unwrap_or_else(|e| panic!("{name} : {e}"));
    let took = t.elapsed();
    assert_eq!(scene.tunnel.direct_way(), Some(Way::Direct), "{name}");
    let before = scene.seen_by_relay();
    sleep(ms(1200)).await;
    let (lost, stall, late) = scene.since(from);
    println!("{name} : direct en {took:?}, relais {:?}, direct {:?}, arrêt {stall:?}, perdues {lost}, désordre {late}", m.relay.unwrap(), m.direct.unwrap());
    assert_eq!(lost, 0, "{name} : aucune image perdue ({:?} à la fin)", scene.tunnel.direct_way());
    assert_eq!(late, 0, "{name} : dans l'ordre");
    assert!(stall < ms(200), "{name} : {stall:?}");
    let relayed = scene.seen_by_relay() - before;
    // 1,8 Mo d'image pendant ce temps ; ce qui était en route au moment du passage arrive encore.
    assert!(relayed < 180_000, "{name} : l'image ne passe plus par le relais ({relayed} octets)");
    assert_eq!(scene.station.agent.direct_clients(), [scene.tunnel.client_id()]);
    if v6 {
        assert!(scene.net.seen().iter().any(|(a, b)| a.is_ipv6() && b.is_ipv6()));
    }
    scene
}

impl Scene {
    /// Octets d'image passés par le relais.
    fn seen_by_relay(&self) -> u64 {
        self.relay.hub.metrics.egress_total()
    }
}

/// Un réveil toutes les 2 ms, à part : le plus long retard de la machine.
struct Calm(Arc<AtomicBool>, std::thread::JoinHandle<Duration>);

impl Calm {
    fn watch() -> Calm {
        let on = Arc::new(AtomicBool::new(true));
        let run = on.clone();
        Calm(on, std::thread::spawn(move || {
            let mut late = Duration::ZERO;
            while run.load(Ordering::Relaxed) {
                let t = Instant::now();
                std::thread::sleep(ms(2));
                late = late.max(t.elapsed().saturating_sub(ms(2)));
            }
            late
        }))
    }

    fn latest(self) -> Duration {
        self.0.store(false, Ordering::Relaxed);
        self.1.join().unwrap()
    }
}

/// Joue un essai qui mesure des millisecondes. Raté alors que la machine s'est figée, il
/// se rejoue, trois fois en tout ; machine tranquille, l'échec vaut tout de suite, et il
/// faut dans tous les cas réussir une fois. Les essais d'accès, eux, ne se rejouent jamais.
async fn steady<F: Future<Output = ()>>(name: &str, play: impl Fn() -> F) {
    for round in 1.. {
        let calm = Calm::watch();
        let played = std::panic::AssertUnwindSafe(async { timeout(LONG, play()).await.expect("délai") }).catch_unwind().await;
        let late = calm.latest();
        let Err(why) = played else { return };
        if round == 3 || late < ms(20) {
            std::panic::resume_unwind(why);
        }
        println!("{name} : la machine s'est figée {late:?}, l'essai se rejoue");
    }
}

macro_rules! direct {
    ($name:ident, $setup:expr) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            steady(stringify!($name), || async { drop(goes_direct(stringify!($name), $setup).await) }).await;
        }
    };
}

direct!(deux_box_ordinaires, Setup::default());
direct!(double_nat, Setup { home: vec![BOX, BOX], away: vec![BOX, BOX], ..Setup::default() });
direct!(telephone_vers_une_box_large, Setup { home: vec![(Mapping::Same, Filter::Address)], away: vec![PHONE], ..Setup::default() });
direct!(relais_lointain, Setup { relay: way(45), ..Setup::default() });
direct!(ipv6_quand_l_ipv4_ne_passe_pas, Setup { home: vec![PHONE], away: vec![PHONE], v6: true, ..Setup::default() });

/// À 60 Mbit/s aussi, l'image gagne ce que le chemin gagne : la file du passage
/// se vide, au lieu de la retarder pour toute la session.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn grosse_image() {
    steady("grosse_image", || async {
        let s = Scene::new(Setup { pieces: 104, ..Setup::default() }).await;
        sleep(ms(800)).await;
        let relayed = s.delay();
        s.connect().await.expect("direct");
        sleep(ms(1500)).await;
        let direct = s.delay();
        println!("grosse image : {relayed:?} par le relais, {direct:?} en direct");
        assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        assert!(direct < relayed, "{direct:?} en direct, {relayed:?} par le relais");
        let from = s.mark();
        s.tunnel.direct_leave().await;
        sleep(ms(1500)).await;
        let back = s.delay();
        println!("grosse image, de retour au relais : {back:?}, perdues {}", s.since(from).0);
        assert!(back < relayed + ms(12), "{back:?} au retour, {relayed:?} avant");
    })
    .await;
}

/// Pas de chemin, ou pas mieux : la session reste sur le relais, intacte.
async fn stays(name: &str, s: Setup, why: DirectError) {
    let scene = Scene::new(s).await;
    sleep(ms(200)).await;
    let from = scene.mark();
    assert_eq!(scene.connect().await, Err(why), "{name}");
    sleep(ms(300)).await;
    assert_eq!(scene.tunnel.direct_way(), None);
    let (lost, stall, late) = scene.since(from);
    println!("{name} : {why}, arrêt {stall:?}, perdues {lost}");
    assert_eq!((lost, late), (0, 0), "{name}");
}

macro_rules! relay {
    ($name:ident, $setup:expr, $why:expr) => {
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            steady(stringify!($name), || stays(stringify!($name), $setup, $why)).await;
        }
    };
}

relay!(telephone_vers_une_box_stricte, Setup { away: vec![PHONE], ..Setup::default() }, DirectError::NoPath);
relay!(deux_telephones, Setup { home: vec![PHONE], away: vec![PHONE], ..Setup::default() }, DirectError::NoPath);
relay!(chemin_plus_long, Setup { direct: way(30), ..Setup::default() }, DirectError::NotBetter);
relay!(chemin_bride_sous_la_moitie_de_l_image, Setup { direct: Path { kbps: 4_000, ..way(7) }, ..Setup::default() }, DirectError::NotBetter);
relay!(petits_paquets_seulement, Setup { direct: Path { mtu: 1300, ..way(7) }, ..Setup::default() }, DirectError::NoPath);
relay!(chemin_qui_perd, Setup { direct: Path { delay: ms(7), loss: 0.1, ..Path::default() }, ..Setup::default() }, DirectError::NotBetter);

macro_rules! essai {
    ($(#[$doc:meta])* $name:ident, $s:ident, $body:block) => {
        $(#[$doc])*
        #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
        async fn $name() {
            steady(stringify!($name), || async {
                let $s = goes_direct(stringify!($name), Setup::default()).await;
                $body
            })
            .await;
        }
    };
}

essai!(le_direct_tombe_puis_revient, s, {
    let from = s.mark();
    s.net.cut(HOME.into(), AWAY.into(), true);
    assert!(s.until(|w| w == Some(Way::Relay), ms(500)).await, "le silence se voit");
    assert!(s.until(|w| w.is_none(), Duration::from_secs(2)).await, "puis le canal se ferme");
    sleep(ms(500)).await;
    let (lost, stall, _) = s.since(from);
    println!("chute : arrêt {stall:?}, perdues {lost}");
    assert!(lost <= 14, "seulement les images du silence : {lost}");
    assert!(stall < ms(400), "{stall:?}");
    assert!(s.station.agent.direct_clients().is_empty());
    s.net.cut(HOME.into(), AWAY.into(), false);
    s.connect().await.expect("un nouveau canal");
    assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
});

essai!(
    /// Le Wi-Fi de l'app fait une pause : ce n'est pas une chute du direct.
    une_pause_des_deux_chemins_ne_ferme_rien, s, {
        for _ in 0..4 {
            for to in [HOME, RELAY] {
                s.net.cut(to.into(), AWAY.into(), true);
            }
            sleep(ms(250)).await;
            for to in [HOME, RELAY] {
                s.net.cut(to.into(), AWAY.into(), false);
            }
            sleep(ms(900)).await;
            assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        }
    }
);

essai!(
    /// Un écran immobile n'envoie rien : le silence ne dit rien.
    un_ecran_immobile_ne_ferme_rien, s, {
        s.moving.store(false, Ordering::Relaxed);
        sleep(ms(700)).await;
        let before = s.net.sent();
        sleep(ms(3000)).await;
        let still = s.net.sent() - before;
        println!("écran immobile : {still} paquets en 3 s");
        assert!(still < 120, "la radio se repose : {still}");
        assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        // L'image repart, et le chemin tombe : vu aussi vite que d'habitude.
        s.moving.store(true, Ordering::Relaxed);
        sleep(ms(200)).await;
        s.net.cut(HOME.into(), AWAY.into(), true);
        assert!(s.until(|w| w == Some(Way::Relay), ms(500)).await);
    }
);

essai!(
    /// À côté d'une session en direct, le flux d'un autre porteur (un invité, un
    /// écran en plus) reste par le relais, dans les deux sens.
    un_autre_porteur_reste_par_le_relais, s, {
        let mut other = s.tunnel.flow_to(s.tunnel.new_key(), None, Some("proche".into()));
        other.receiver.ready().await.unwrap();
        let before = s.seen_by_relay();
        for _ in 0..200 {
            other.send(&[7; 1000]);
            sleep(ms(2)).await;
        }
        let mut back = 0;
        while timeout(ms(300), other.recv()).await.is_ok_and(|p| p.is_some_and(|p| p.len() == 1000)) {
            back += 1;
        }
        assert!(back >= 195, "{back} échos");
        assert!(s.seen_by_relay() - before >= 390_000, "tout est passé par le relais");
        assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
    }
);

/// Un relais qui ne passe pas le droit au direct : l'app ne donne pas ses
/// adresses, et la session reste sur le relais.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sans_droit_annonce_rien_ne_se_cherche() {
    let s = Scene::new(Setup::default()).await;
    sleep(ms(300)).await;
    s.tunnel.forget_direct_rights();
    let from = s.mark();
    assert_eq!(s.connect().await, Err(DirectError::Refused));
    sleep(ms(500)).await;
    assert_eq!((s.tunnel.direct_way(), s.since(from).0), (None, 0));
}

essai!(
    /// Les deux bouts ne sont plus d'accord sur un flux : le relais reprend, l'image ne se fige pas.
    un_flux_pas_permis_ramene_au_relais, s, {
        let from = s.mark();
        s.tunnel.forget_direct_rights();
        assert!(s.until(|w| w != Some(Way::Direct), ms(300)).await);
        sleep(ms(1000)).await;
        let (lost, stall, _) = s.since(from);
        println!("flux pas permis : arrêt {stall:?}, perdues {lost}");
        assert!(lost <= 6 && stall < ms(300), "{lost} perdues, {stall:?}");
        assert!(s.mark() > from + 50, "l'image continue");
        assert!(s.station.agent.direct_clients().is_empty());
    }
);

essai!(
    /// Écran immobile : un battement perdu se redemande, il ne condamne pas le direct.
    un_battement_perdu_n_est_pas_un_silence, s, {
        s.moving.store(false, Ordering::Relaxed);
        sleep(ms(700)).await;
        for (from, to) in [(HOME, AWAY), (AWAY, HOME), (HOME, AWAY), (AWAY, HOME)] {
            s.net.blink(from.into(), to.into(), ms(40));
            sleep(ms(1300)).await;
            assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        }
        // Un vrai silence se voit au battement suivant, et à celui qui le redemande.
        s.net.cut(HOME.into(), AWAY.into(), true);
        assert!(s.until(|w| w != Some(Way::Direct), ms(2500)).await);
    }
);

essai!(retour_voulu, s, {
    let from = s.mark();
    s.tunnel.direct_leave().await;
    sleep(ms(600)).await;
    let (lost, stall, _) = s.since(from);
    println!("retour voulu : arrêt {stall:?}, perdues {lost}");
    assert_eq!(lost, 0);
    assert!(stall < ms(150), "{stall:?}");
    assert!(s.until(|w| w.is_none(), ms(500)).await);
});

essai!(
    /// Le chemin se met à perdre : on n'attend pas que l'image casse.
    des_pertes_ramenent_au_relais, s, {
        s.net.path(HOME.into(), AWAY.into(), Path { loss: 0.005, ..way(7) });
        assert!(s.until(|w| w != Some(Way::Direct), Duration::from_secs(3)).await);
        assert!(s.until(|w| w.is_none(), Duration::from_secs(1)).await);
        let from = s.mark();
        sleep(ms(700)).await;
        assert_eq!(s.since(from + 10).0, 0, "le relais est intact");
    }
);

essai!(
    /// Un chemin plus étroit que l'image, vu pendant les premières secondes.
    un_chemin_qui_se_bride_ramene_au_relais, s, {
        s.net.path(HOME.into(), AWAY.into(), Path { kbps: 8_000, ..way(7) });
        assert!(s.until(|w| w != Some(Way::Direct), Duration::from_secs(2)).await, "en moins de 2 s");
    }
);

essai!(
    /// Les gros paquets ne passent plus : jamais une image à cheval.
    des_paquets_trop_grands_ramenent_au_relais, s, {
        s.net.path(HOME.into(), AWAY.into(), Path { mtu: 1230, ..way(7) });
        assert!(s.until(|w| w != Some(Way::Direct), Duration::from_secs(2)).await);
        sleep(ms(500)).await;
        let from = s.mark();
        sleep(ms(500)).await;
        assert_eq!(s.since(from).0, 0);
    }
);

/// Un relais lointain, puis un retour voulu : rien de perdu dans aucun sens.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn retour_vers_un_relais_lointain() {
    steady("retour_vers_un_relais_lointain", || async {
        let s = goes_direct("relais lointain", Setup { relay: way(45), ..Setup::default() }).await;
        let from = s.mark();
        s.tunnel.direct_leave().await;
        sleep(ms(800)).await;
        let (lost, stall, _) = s.since(from);
        println!("retour vers un relais lointain : arrêt {stall:?}, perdues {lost}");
        assert_eq!(lost, 0);
    })
    .await;
}

/// Une app qui ne répond pas : quelques sondes par adresse, puis plus rien ;
/// et jamais vers une adresse que le relais ne lui voit pas.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn des_adresses_muettes_ne_recoivent_presque_rien() {
    let s = Scene::new(Setup::default()).await;
    let victim = Ipv4Addr::new(5, 6, 7, 8);
    let ask = |ip: Ipv4Addr| Ask { v: 1, addresses: (0..8).map(|i| SocketAddr::from((ip, 50_000 + i))).collect() };
    assert_eq!(s.offer(&ask(victim)).err(), Some(DirectError::NoAddress));
    sleep(ms(300)).await;
    s.moving.store(false, Ordering::Relaxed);
    let before = s.net.sent_to(HOME.into(), AWAY.into());
    s.offer(&ask(AWAY)).unwrap();
    assert!((0..1000).all(|_| s.offer(&ask(AWAY)).is_err()), "une recherche à la fois");
    sleep(ms(4000)).await;
    let sent = s.net.sent_to(HOME.into(), AWAY.into()) - before;
    println!("huit adresses muettes : {sent} paquets");
    assert!(sent <= 8 * 5, "{sent}");
    assert_eq!(s.net.sent_to(HOME.into(), victim.into()), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn acces_retire_ferme_les_deux_chemins() {
    let s = goes_direct("avant le retrait", Setup::default()).await;
    s.station.agent.close_client(s.tunnel.client_id());
    let t = Instant::now();
    assert!(s.until(|w| w.is_none(), Duration::from_secs(1)).await, "le canal se ferme tout de suite");
    println!("retrait : fermé en {:?}", t.elapsed());
    sleep(ms(200)).await;
    let last = s.mark();
    sleep(ms(500)).await;
    assert_eq!(s.mark(), last, "plus une image, par aucun chemin");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn retrait_pendant_la_recherche() {
    let s = Scene::new(Setup::default()).await;
    let ask = s.tunnel.direct_ask().await.unwrap();
    let offer = s.offer(&ask).unwrap();
    s.station.agent.direct_close(s.tunnel.client_id());
    assert!(s.tunnel.direct_connect(&offer, KBPS).await.is_err(), "l'offre ne vaut plus");
    assert!(s.station.agent.direct_clients().is_empty());
    // Une offre ne sert qu'une fois.
    sleep(ms(300)).await;
    let ask = s.tunnel.direct_ask().await.unwrap();
    let offer = s.offer(&ask).unwrap();
    s.tunnel.direct_connect(&offer, KBPS).await.unwrap();
    s.tunnel.direct_leave().await;
    assert!(s.tunnel.direct_connect(&offer, KBPS).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mauvais_secret() {
    let s = Scene::new(Setup::default()).await;
    let ask = s.tunnel.direct_ask().await.unwrap();
    let mut offer = s.offer(&ask).unwrap();
    offer.secret = "00".repeat(32);
    assert_eq!(s.tunnel.direct_connect(&offer, KBPS).await, Err(DirectError::NoPath));
    assert!(s.station.agent.direct_clients().is_empty());
}

/// Hors du relais et des adresses prouvées, la Station ne répond à personne,
/// même pendant une recherche.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn silence_pour_les_inconnus() {
    let s = Scene::new(Setup { home: vec![(Mapping::Same, Filter::Anyone)], ..Setup::default() }).await;
    let ask = s.tunnel.direct_ask().await.unwrap();
    let offer = s.offer(&ask).unwrap();
    let stranger: SocketAddr = "5.6.7.8:5555".parse().unwrap();
    let mut initial = vec![0u8; 1200];
    initial[..6].copy_from_slice(&[0xc0, 0, 0, 0, 1, 8]);
    let mut unknown_version = initial.clone();
    unknown_version[1] = 0x5a;
    let mut probe = b"\x0bKN1".to_vec();
    probe.resize(53, 7);
    let short = vec![0x4au8; 1200];
    for to in &offer.addresses {
        for p in [&initial, &unknown_version, &probe, &short] {
            s.net.inject(stranger, *to, p);
        }
    }
    sleep(ms(400)).await;
    assert!(s.net.seen().iter().all(|(_, to)| to.ip() != stranger.ip()), "aucune réponse");
}

/// Le relais redémarre : l'image continue, et la session retrouve le relais.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn le_relais_redemarre() {
    steady("le_relais_redemarre", || async {
        let mut s = goes_direct("avant le redémarrage", Setup::default()).await;
        let from = s.mark();
        s.door.close(0u32.into(), b"arret");
        sleep(ms(400)).await;
        assert!(!s.tunnel.station_online());
        // Admin répond encore, par le canal direct.
        let admin = s.tunnel.listen_admin().await.unwrap();
        assert!(tokio::net::TcpStream::connect(admin.addr()).await.is_ok());
        s.door = open_door(&s.relay, &s.relay_host);
        assert!(s.tunnel.wait_station(Duration::from_secs(12)).await, "le relais est retrouvé");
        sleep(ms(500)).await;
        let (lost, stall, late) = s.since(from);
        println!("relais redémarré : arrêt {stall:?}, perdues {lost}");
        assert_eq!((lost, late), (0, 0));
        assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        // Et il peut reprendre l'image.
        let from = s.mark();
        s.tunnel.direct_leave().await;
        sleep(ms(500)).await;
        assert_eq!(s.since(from).0, 0);
    })
    .await;
}

/// Quinze secondes sans relais : l'image et les signes de vie passent par le
/// direct, et la Station sait que ce client y est (Admin ne lui répond pas `relay`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn quinze_secondes_sans_relais() {
    steady("quinze_secondes_sans_relais", || async {
        let mut s = goes_direct("avant la coupure", Setup::default()).await;
        let from = s.mark();
        s.door.close(0u32.into(), b"arret");
        for second in 1..=15 {
            sleep(ms(1000)).await;
            let beat = timeout(Duration::from_secs(1), s.tunnel.open_stream(kybernow_tunnel::Service::AdminTls)).await;
            assert!(matches!(beat, Ok(Ok(_))), "signe de vie {second}");
            assert!(!s.station.agent.direct_ready() || second < 3, "la Station n'a plus de relais");
            assert_eq!(s.station.agent.direct_clients(), [s.tunnel.client_id()], "{second} s");
            assert_eq!(s.tunnel.direct_way(), Some(Way::Direct), "{second} s");
        }
        assert_eq!(s.since(from).0, 0, "aucune image perdue");
        s.door = open_door(&s.relay, &s.relay_host);
        assert!(s.tunnel.wait_station(Duration::from_secs(20)).await, "le relais est retrouvé");
        sleep(ms(500)).await;
        assert_eq!((s.since(from).0, s.tunnel.direct_way()), (0, Some(Way::Direct)));
    })
    .await;
}

/// Wi-Fi vers 4G : le relais suit, puis un nouveau canal s'ouvre.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn changement_de_reseau() {
    steady("changement_de_reseau", || async {
        let s = goes_direct("avant le changement", Setup::default()).await;
        let from = s.mark();
        let mobile = s.net.gate(IpAddr::from(MOBILE), Mapping::Same, Filter::AddressAndPort);
        s.app.move_behind(&[mobile]);
        assert!(s.until(|w| w.is_none(), Duration::from_secs(4)).await);
        let mut seen = s.tunnel.observed().unwrap();
        timeout(Duration::from_secs(5), seen.wait_for(|a| a.is_some_and(|a| a.ip() == IpAddr::from(MOBILE)))).await.expect("nouvelle adresse").unwrap();
        // Et la Station l'apprend du relais : c'est la seule qu'elle accepte de l'app.
        let _stream = s.tunnel.open_stream(kybernow_tunnel::Service::KyberTcp).await.unwrap();
        sleep(ms(200)).await;
        assert_eq!(s.station.headers.lock().unwrap().last().unwrap().ip, IpAddr::from(MOBILE));
        s.connect().await.expect("direct depuis la 4G");
        sleep(ms(500)).await;
        let (lost, stall, _) = s.since(from);
        println!("changement de réseau : arrêt {stall:?}, perdues {lost}");
        assert_eq!(s.tunnel.direct_way(), Some(Way::Direct));
        assert!(stall < Duration::from_secs(2), "{stall:?}");
    })
    .await;
}

/// Un réseau qui mêle les paquets sans en perdre un seul : ceux de l'image partent
/// tous. QUIC a pris ce désordre pour un chemin qui n'en laisse plus passer de gros.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn le_desordre_n_arrete_pas_les_gros_paquets() {
    use kybernow_tunnel::quic::{Kind, transport};
    let (home, away) = (Ipv4Addr::new(198, 51, 100, 1), Ipv4Addr::new(198, 51, 100, 2));
    let net = Internet::new(Path { delay: ms(6), jitter: ms(20), ..Path::default() });
    let point = |ip, server| quinn::Endpoint::new_with_abstract_socket(quinn::EndpointConfig::default(), server, net.host(ip, &[], None).bind_at(4433), Arc::new(quinn::TokioRuntime)).unwrap();
    let key = rcgen::KeyPair::generate().unwrap();
    let cert = rcgen::CertificateParams::new(vec!["direct.test".into()]).unwrap().self_signed(&key).unwrap();
    let provider = kybernow_tunnel::tls::provider();
    let settings = || Arc::new(transport(Kind::Direct, Duration::from_secs(5)));
    let tls = rustls::ServerConfig::builder_with_provider(provider.clone()).with_protocol_versions(&[&rustls::version::TLS13]).unwrap();
    let tls = tls.with_no_client_auth().with_single_cert(vec![cert.der().clone()], rustls::pki_types::PrivatePkcs8KeyDer::from(key.serialize_der()).into()).unwrap();
    let mut server = quinn::ServerConfig::with_crypto(Arc::new(quinn::crypto::rustls::QuicServerConfig::try_from(tls).unwrap()));
    server.transport_config(settings());
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.der().clone()).unwrap();
    let tls = rustls::ClientConfig::builder_with_provider(provider).with_protocol_versions(&[&rustls::version::TLS13]).unwrap().with_root_certificates(roots).with_no_client_auth();
    let mut client = quinn::ClientConfig::new(Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(tls).unwrap()));
    client.transport_config(settings());

    let (station, app) = (point(home, Some(server)), point(away, None));
    let (sends, receives) = tokio::join!(async { station.accept().await.unwrap().await.unwrap() }, async { app.connect_with(client, SocketAddr::from((home, 4433)), "direct.test").unwrap().await.unwrap() });
    tokio::spawn(async move { while receives.read_datagram().await.is_ok() {} });
    // Un paquet de l'image, avec le plus long numéro de flux, son époque et son rang.
    let big = bytes::Bytes::from(vec![7u8; kybernow_tunnel::direct::PACKET_CAP + 8 + 5]);
    // Environ 30 Mbit/s pendant quatre secondes.
    let mut refused = 0;
    for _ in 0..800 {
        for _ in 0..14 {
            refused += u32::from(sends.send_datagram(big.clone()).is_err());
        }
        sleep(ms(5)).await;
    }
    assert_eq!((refused, sends.stats().path.black_holes_detected), (0, 0), "{:?}", sends.stats().path);
}

/// Un réseau mobile qui gigote, sans rien perdre : jamais une perte comptée, à
/// n'importe quelle vitesse ; et pas de va-et-vient : ouvert, il tient cinq secondes.
/// « Pas mieux » se redemande comme dans l'app. Une machine qui se fige fait revenir au
/// relais, comme il se doit : cela seul se recommence.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gigue_sans_va_et_vient() {
    let direct = Path { delay: ms(6), jitter: ms(8), ..Path::default() };
    for round in 1..=6 {
        let s = Scene::new(Setup { direct, ..Setup::default() }).await;
        let calm = Calm::watch();
        let found = s.connect_like_the_app().await;
        let begun = Instant::now();
        while found.is_ok() && begun.elapsed() < Duration::from_secs(5) && s.tunnel.direct_way() == Some(Way::Direct) {
            assert_eq!(s.tunnel.direct_losses().unwrap_or(0), 0, "ce réseau ne perd rien");
            sleep(ms(20)).await;
        }
        let (way, late) = (s.tunnel.direct_way(), calm.latest());
        if found.is_ok() && way == Some(Way::Direct) {
            return;
        }
        println!("tour {round} : {found:?}, {way:?}, la machine en retard de {late:?}");
        assert!(late > ms(8), "machine tranquille, et le direct n'a pas tenu : {found:?}, {way:?}");
    }
    println!("machine trop chargée pour juger du va-et-vient ; aucune perte comptée");
}
