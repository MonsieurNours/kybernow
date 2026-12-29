//! Le relais entier sur la boucle locale : une fausse Station (agent du
//! tunnel), une fausse app (tunnel et points d'écoute locaux), des échos TCP
//! et UDP, le repli TCP, les autorisations, les codes et l'attente avec un
//! faux Admin, la page du relais et le mandataire du navigateur.

mod common;

use std::time::Duration;

use common::*;
use kybernow_tunnel::client::{ClientConfig, Tunnel};
use kybernow_tunnel::direct::SystemNet;
use kybernow_tunnel::lookup::CodeLookup;
use kybernow_tunnel::{StreamKind, Transport, TunnelError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;

const T: Duration = Duration::from_secs(20);

fn client_cfg(relay: &kybernow_relay::Relay, pki: &Pki, station: &str, force_tcp: bool) -> ClientConfig {
    ClientConfig { relay: relay_addr(relay), station: station.into(), roots: Some(pki.roots.clone()), force_tcp, version: None, share_code: None, net: SystemNet::shared() }
}

/// Écho TCP puis UDP par le point d'écoute Kyber du tunnel (même port).
async fn echo_through(tunnel: &Tunnel) {
    let kyber = tunnel.listen_kyber(None).await.unwrap();
    let mut tcp = TcpStream::connect(kyber.addr()).await.unwrap();
    let big: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    tcp.write_all(&big).await.unwrap();
    let mut back = vec![0u8; big.len()];
    timeout(T, tcp.read_exact(&mut back)).await.expect("écho TCP").unwrap();
    assert_eq!(back, big);
    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    udp.connect(kyber.addr()).await.unwrap();
    for i in 0..20u8 {
        let packet = vec![i; 1200];
        udp.send(&packet).await.unwrap();
        let mut buf = [0u8; 2048];
        let n = timeout(T, udp.recv(&mut buf)).await.expect("écho UDP").unwrap();
        assert_eq!(&buf[..n], &packet[..]);
    }
}

async fn tcp_et_udp(station_tcp: bool, client_tcp: bool) {
    let pki = pki();
    let relay = relay(&pki, |_| {}).await;
    let station = fake_station(relay_addr(&relay), pki.roots.clone(), station_tcp, Policy::default());
    station.joined().await;
    assert_eq!(station.agent.transport(), Some(if station_tcp { Transport::Tcp } else { Transport::Quic }));
    let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), client_tcp)).await.unwrap();
    assert!(tunnel.wait_station(T).await);
    echo_through(&tunnel).await;
    let stats = tunnel.stats();
    assert!(stats.connected && stats.station_online);
    assert_eq!(stats.transport, Some(if client_tcp { Transport::Tcp } else { Transport::Quic }));
    // L'en-tête vient du relais : l'identifiant du client et son adresse.
    let headers = station.headers.lock().unwrap().clone();
    let h = headers.iter().find(|h| h.kind == StreamKind::KyberTcp).expect("flux Kyber");
    assert_eq!(h.client, tunnel.client_id());
    assert_eq!(h.ip.to_string(), "127.0.0.1");
    let metrics = relay.hub.metrics.render(&relay.hub.gauges());
    assert!(metrics.contains("relay_datagrams_total{result=\"forwarded\"}"));
    assert!(!metrics.contains("relay_datagrams_total{result=\"forwarded\"} 0"), "{metrics}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tcp_et_udp_par_quic() {
    timeout(T * 2, tcp_et_udp(false, false)).await.expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn tcp_et_udp_par_le_repli_tcp() {
    timeout(T * 2, tcp_et_udp(true, true)).await.expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn station_en_tcp_app_en_quic() {
    timeout(T * 2, tcp_et_udp(true, false)).await.expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn autorisations_refusees_par_la_station() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let policy = Policy { flows: false, kyber_tcp: false, ..Policy::default() };
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, policy);
        station.joined().await;
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        match tunnel.open_flow(1).await {
            Err(TunnelError::FlowRefused(why)) => assert_eq!(why, "not_authorized"),
            other => panic!("flux accepté : {:?}", other.err()),
        }
        // Le flux TCP vers Kyber est lâché par la Station : fermé chez l'app.
        let kyber = tunnel.listen_kyber(None).await.unwrap();
        let mut tcp = TcpStream::connect(kyber.addr()).await.unwrap();
        let _ = tcp.write_all(b"bonjour").await;
        let mut buf = [0u8; 16];
        let n = timeout(T, tcp.read(&mut buf)).await.expect("fermeture").unwrap_or(0);
        assert_eq!(n, 0);
    })
    .await
    .expect("délai");
}

/// Une console que voit la Station (docs/relais.md, « Consoles PlayStation ») :
/// les flux UDP et TCP portent `to: "console"`, son identifiant et le port,
/// que le relais fait suivre tels quels ; la Station refuse le reste.
async fn console_par_la_station(client_tcp: bool) {
    use kybernow_tunnel::ConsoleTarget;
    let pki = pki();
    let relay = relay(&pki, |_| {}).await;
    let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
    station.joined().await;
    let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), client_tcp)).await.unwrap();
    assert!(tunnel.wait_station(T).await);
    // Takion (UDP 9296) : un point d'écoute local, des paquets de 1200 octets.
    let takion = tunnel.listen_console(ConsoleTarget::new(CONSOLE, 9296)).await.unwrap();
    assert!(takion.addr().ip().is_loopback());
    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    udp.connect(takion.addr()).await.unwrap();
    for i in 0..10u8 {
        let packet = vec![i; 1200];
        udp.send(&packet).await.unwrap();
        let mut buf = [0u8; 2048];
        let n = timeout(T, udp.recv(&mut buf)).await.expect("écho de la console").unwrap();
        assert_eq!(&buf[..n], &packet[..]);
    }
    // Un autre socket vers le même port de la console (la recherche, le réveil
    // en prennent un neuf à chaque fois) : le même flux, la réponse va au dernier.
    let other = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    other.connect(takion.addr()).await.unwrap();
    other.send(b"encore").await.unwrap();
    let mut buf = [0u8; 64];
    let n = timeout(T, other.recv(&mut buf)).await.expect("écho au dernier socket").unwrap();
    assert_eq!(&buf[..n], b"encore");
    let to_takion = station.flow_targets.lock().unwrap().iter().filter(|t| t.as_ref().is_some_and(|c| c.port == 9296)).count();
    assert_eq!(to_takion, 1, "un seul flux par port de la console");
    // La session (TCP 9295) : l'en-tête du relais porte la console et le port.
    let session = tunnel.listen_console(ConsoleTarget::new(CONSOLE, 9295)).await.unwrap();
    let mut tcp = TcpStream::connect(session.addr()).await.unwrap();
    tcp.write_all(b"GET /sie/ps5/rp/sess/init").await.unwrap();
    let mut back = vec![0u8; 5 + 25];
    timeout(T, tcp.read_exact(&mut back)).await.expect("écho TCP").unwrap();
    assert_eq!(&back, b"9295:GET /sie/ps5/rp/sess/init");
    let headers = station.headers.lock().unwrap().clone();
    let h = headers.iter().find(|h| h.kind == StreamKind::ConsoleTcp).expect("flux vers la console");
    assert_eq!(h.console(), Some(ConsoleTarget::new(CONSOLE, 9295)));
    assert_eq!(h.client, tunnel.client_id());
    // Console inconnue, port interdit : refusés par la Station, avec la raison.
    let refused = |c: ConsoleTarget| {
        let tunnel = tunnel.clone();
        async move {
            let mut f = tunnel.flow_to(tunnel.new_key(), Some(c), None);
            match f.receiver.ready().await {
                Err(TunnelError::FlowRefused(why)) => why,
                other => panic!("flux accepté : {other:?}"),
            }
        }
    };
    assert_eq!(refused(ConsoleTarget::new("AAAAAAAAAAAA", 9296)).await, "console_unknown");
    assert_eq!(refused(ConsoleTarget::new(CONSOLE, 22)).await, "port_forbidden");
    let targets = station.flow_targets.lock().unwrap().clone();
    assert_eq!(targets.first(), Some(&Some(ConsoleTarget::new(CONSOLE, 9296))), "la cible arrive à la Station");
    // Kyber reste Kyber : un flux sans cible.
    echo_through(&tunnel).await;
    assert!(station.flow_targets.lock().unwrap().iter().any(Option::is_none));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn console_par_la_station_en_quic() {
    timeout(T * 2, console_par_la_station(false)).await.expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn console_par_la_station_en_repli_tcp() {
    timeout(T * 2, console_par_la_station(true)).await.expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn station_absente_puis_connectee() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let identity = std::sync::Arc::new(kybernow_tunnel::StationIdentity::generate().unwrap());
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, identity.id(), false)).await.unwrap();
        assert!(!tunnel.station_online());
        assert_eq!(tunnel.open_stream(kybernow_tunnel::Service::AdminTls).await.err(), Some(TunnelError::StationOffline));
        assert_eq!(tunnel.presence(&[identity.id().to_string()]).await.unwrap(), vec![false]);
        let station = fake_station_with(identity.clone(), relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        assert!(tunnel.wait_station(T).await, "le relais prévient l’app");
        assert_eq!(tunnel.presence(&[identity.id().to_string()]).await.unwrap(), vec![true]);
        let alone = kybernow_tunnel::client::presence(&relay_addr(&relay), Some(pki.roots.clone()), &[identity.id().to_string()]).await.unwrap();
        assert_eq!(alone, vec![true]);
        echo_through(&tunnel).await;
    })
    .await
    .expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reconnexion_de_la_station() {
    timeout(T * 3, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let identity = std::sync::Arc::new(kybernow_tunnel::StationIdentity::generate().unwrap());
        let station = fake_station_with(identity.clone(), relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let code = station.agent.reserve(Some("424242")).await.unwrap();
        assert_eq!(code, "424242");
        let other = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        other.joined().await;
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, identity.id(), false)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        let kyber = tunnel.listen_kyber(None).await.unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        udp.connect(kyber.addr()).await.unwrap();
        let mut buf = [0u8; 64];
        udp.send(b"avant").await.unwrap();
        let n = timeout(T, udp.recv(&mut buf)).await.unwrap().unwrap();
        assert_eq!(&buf[..n], b"avant");
        // La Station part (Admin redémarre) puis revient avec la même clé.
        drop(station);
        let deadline = tokio::time::Instant::now() + T;
        while tunnel.station_online() {
            assert!(tokio::time::Instant::now() < deadline, "le relais n’a pas vu partir la Station");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        // Pendant la coupure, le code reste à la Station partie (120 s).
        assert_ne!(other.agent.reserve(Some("424242")).await.unwrap(), "424242");
        let station = fake_station_with(identity.clone(), relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        assert!(tunnel.wait_station(T).await);
        // Le même port local : le flux est rouvert de lui-même.
        let mut got = None;
        for _ in 0..50 {
            udp.send(b"apres").await.unwrap();
            if let Ok(Ok(n)) = timeout(Duration::from_millis(200), udp.recv(&mut buf)).await {
                got = Some(buf[..n].to_vec());
                break;
            }
        }
        assert_eq!(got.as_deref(), Some(&b"apres"[..]));
        // Revenue, elle reprend son code.
        assert_eq!(station.agent.reserve(Some("424242")).await.unwrap(), "424242");
    })
    .await
    .expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn codes_puis_attente_avec_un_faux_admin() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let code = station.agent.reserve(None).await.unwrap();
        // Une autre Station ne prend pas ce code.
        let other = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        other.joined().await;
        assert_ne!(other.agent.reserve(Some(&code)).await.unwrap(), code);
        // L'app cherche le code chez le relais.
        let r = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/v1/codes/{code}"), &[]).await.unwrap();
        assert_eq!(r.status, 200, "{}", r.body);
        let found: CodeLookup = serde_json::from_str(&r.body).unwrap();
        assert_eq!(found.station, station.id());
        assert_eq!(found.admin_fp, station.admin_fp);
        assert!(found.online && found.verify(), "clé et signature de la Station");
        // Tunnel, puis join et wait de bout en bout, Admin épinglé.
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, &found.station, false)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        let admin = tunnel.listen_admin().await.unwrap();
        let join = admin_request(admin.addr(), &found.admin_fp, "/api/share/join").await.unwrap();
        assert_eq!(join.status, 202);
        assert!(join.body.contains("\"pending\":true"));
        let wait = admin_request(admin.addr(), &found.admin_fp, "/api/share/wait").await.unwrap();
        assert_eq!(wait.status, 202);
        let wait = admin_request(admin.addr(), &found.admin_fp, "/api/share/wait").await.unwrap();
        assert_eq!(wait.status, 200);
        assert!(wait.body.contains("\"relay\":true"));
        // Une empreinte fausse : le TLS de bout en bout refuse.
        assert!(admin_request(admin.addr(), &kybernow_tunnel::id::fingerprint(b"autre"), "/api/share/join").await.is_err());
        let h = station.headers.lock().unwrap().iter().find(|h| h.kind == StreamKind::AdminTls).cloned().unwrap();
        assert_eq!(h.client, tunnel.client_id());
        // Le code libéré n'est plus trouvé.
        station.agent.release(&code);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let r = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/v1/codes/{code}"), &[]).await.unwrap();
        assert_eq!(r.status, 404);
        assert!(r.body.contains("unknown_code"));
    })
    .await
    .expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attente_refusee() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), true, Policy { wait_status: 403, ..Policy::default() });
        station.joined().await;
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), true)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        let admin = tunnel.listen_admin().await.unwrap();
        assert_eq!(admin_request(admin.addr(), &station.admin_fp, "/api/share/join").await.unwrap().status, 202);
        assert_eq!(admin_request(admin.addr(), &station.admin_fp, "/api/share/wait").await.unwrap().status, 202);
        let refused = admin_request(admin.addr(), &station.admin_fp, "/api/share/wait").await.unwrap();
        assert_eq!(refused.status, 403);
        assert!(refused.body.contains("refused"));
    })
    .await
    .expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pages_du_relais() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let code = station.agent.reserve(Some("135790")).await.unwrap();
        let home = https(&relay, &pki.roots, DOMAIN, "GET", "/", &[("accept-language", "fr-FR,fr;q=0.9")]).await.unwrap();
        assert_eq!(home.status, 200);
        assert!(home.body.contains("Découvrir KyberNow"));
        assert!(home.body.contains("Rejoindre un ordinateur"));
        assert!(home.body.contains(r#"<form method="get" action="/j">"#));
        let home_en = https(&relay, &pki.roots, DOMAIN, "GET", "/", &[("accept-language", "en-GB")]).await.unwrap();
        assert!(home_en.body.contains("Discover KyberNow"));
        assert!(home_en.body.contains("Join a computer"));
        // Le choix du visiteur (?lang=) passe avant le navigateur ; les réponses disent qu'elles varient.
        let chosen = https(&relay, &pki.roots, DOMAIN, "GET", "/?lang=en", &[("accept-language", "fr-FR")]).await.unwrap();
        assert!(chosen.body.contains("Join a computer") && chosen.body.contains(r#"<html lang="en""#));
        assert_eq!(home.headers.get("vary").unwrap(), "accept-language");
        assert_eq!(home.headers.get("cache-control").unwrap(), "no-store");
        // Pas de cookie ; la politique de contenu ne laisse venir que le relais, et rien d'écrit en ligne.
        assert!(home.headers.get("set-cookie").is_none());
        let policy = home.headers.get("content-security-policy").unwrap().to_str().unwrap();
        for part in ["default-src 'none'", "script-src 'self'", "style-src 'self'", "font-src 'self'", "img-src 'self'", "form-action 'self'", "frame-ancestors 'none'"] {
            assert!(policy.contains(part), "politique : {part}");
        }
        assert!(!policy.contains("unsafe"));
        // Un seul script : les six cases du code.
        assert_eq!(home.body.matches("<script").count(), 1);
        assert!(home.body.contains("<script src=\"/assets/accueil.js?v="));
        let j = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/j/{code}"), &[]).await.unwrap();
        assert_eq!(j.status, 302);
        let port = relay.addr.port();
        assert_eq!(
            j.headers.get("location").unwrap().to_str().unwrap(),
            format!("https://{}.{DOMAIN}:{port}/link/?join={code}", station.id())
        );
        let form = https(&relay, &pki.roots, DOMAIN, "GET", "/j?code=135+790", &[]).await.unwrap();
        assert_eq!(form.status, 302, "le formulaire accepte « 135 790 »");
        let unknown = https(&relay, &pki.roots, DOMAIN, "GET", "/j/000000", &[("accept-language", "fr")]).await.unwrap();
        assert_eq!(unknown.status, 404);
        assert!(unknown.body.contains("Aucun partage avec ce code"));
        let bad = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/codes/12a456", &[]).await.unwrap();
        assert_eq!(bad.status, 400);
        let health = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/health", &[]).await.unwrap();
        assert_eq!(health.status, 200);
        assert!(health.body.contains("\"ok\":true"));
        assert_eq!(https(&relay, &pki.roots, DOMAIN, "GET", "/privacy", &[]).await.unwrap().status, 200);
        // Un nom qui n'est ni le relais ni une Station : connexion fermée.
        assert!(https(&relay, &pki.roots, &format!("www.{DOMAIN}"), "GET", "/", &[]).await.is_err());
        // Les métriques ne contiennent jamais un code.
        let metrics = relay.hub.metrics.render(&relay.hub.gauges());
        assert!(!metrics.contains(&code));
        assert!(metrics.contains("relay_code_lookups_total{result=\"found\"}"));
        let addr = relay.metrics_addr.unwrap();
        assert!(kybernow_relay::metrics::healthcheck(addr));
    })
    .await
    .expect("délai");
}

/// Les fichiers que l'accueil cite (`/assets/…?v=…`) : servis par le relais, gardés un an.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fichiers_de_la_page_d_accueil() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let home = https(&relay, &pki.roots, DOMAIN, "GET", "/", &[]).await.unwrap();
        let mut urls: Vec<String> = home
            .body
            .split('"')
            .filter(|s| s.starts_with("/assets/"))
            .map(str::to_string)
            .collect();
        urls.sort();
        urls.dedup();
        assert_eq!(urls.len(), 5, "feuille de styles, police, symbole, cristal et script : {urls:?}");
        for url in &urls {
            let name = url.trim_start_matches("/assets/").split('?').next().unwrap();
            let r = https(&relay, &pki.roots, DOMAIN, "GET", url, &[]).await.unwrap();
            assert_eq!(r.status, 200, "{url}");
            let asset = kybernow_relay::assets::get(name).unwrap();
            assert_eq!(r.headers.get("content-type").unwrap(), asset.mime, "{url}");
            assert_eq!(r.headers.get("cache-control").unwrap(), "public, max-age=31536000, immutable", "{url}");
            assert_eq!(r.headers.get("x-content-type-options").unwrap(), "nosniff");
            assert_eq!(r.headers.get("content-length").unwrap().to_str().unwrap(), asset.body.len().to_string(), "{url}");
            assert!(r.headers.get("set-cookie").is_none());
        }
        // La feuille de styles : les jetons de la charte, la mise en page, les polices du relais avec la version.
        let css_url = urls.iter().find(|u| u.starts_with("/assets/relais.css")).unwrap();
        let css = https(&relay, &pki.roots, DOMAIN, "GET", css_url, &[]).await.unwrap();
        assert!(css.body.contains("--kn-accent") && css.body.contains(".r-saisie"));
        assert!(css.body.contains(&format!("/assets/archivo.woff2?v={}", kybernow_relay::assets::version())));
        assert!(css.headers.get("content-type").unwrap().to_str().unwrap().starts_with("text/css"));
        // Les polices sont du woff2.
        let font = https(&relay, &pki.roots, DOMAIN, "GET", "/assets/martian-mono.woff2", &[]).await.unwrap();
        assert_eq!(font.headers.get("content-type").unwrap(), "font/woff2");
        assert!(font.body.starts_with("wOF2"));
        // Un fichier qui n'existe pas, ou un chemin qui sort du dossier : la page « introuvable », sans fichier.
        for path in ["/assets/inconnu.css", "/assets/", "/assets/../src/web.rs", "/assets/share.css/x"] {
            let r = https(&relay, &pki.roots, DOMAIN, "GET", path, &[("accept-language", "fr")]).await.unwrap();
            assert_eq!(r.status, 404, "{path}");
            assert!(r.body.contains("Cette page n’existe pas"), "{path}");
        }
        // Les fichiers se lisent aussi par HEAD, jamais par POST.
        let head = https(&relay, &pki.roots, DOMAIN, "HEAD", css_url, &[]).await.unwrap();
        assert_eq!(head.status, 200);
        let post = https(&relay, &pki.roots, DOMAIN, "POST", css_url, &[]).await.unwrap();
        assert_eq!(post.status, 405);
        // Les autres pages ont la même politique et le même style ; l'accueil peut en plus envoyer son
        // formulaire vers une Station de ce relais (la redirection de `/j`), et nulle part ailleurs.
        let home_policy = kybernow_relay::web::home_policy(DOMAIN, relay.addr.port(), None);
        assert!(home_policy.contains(&format!("form-action 'self' https://*.{DOMAIN}:{};", relay.addr.port())));
        for path in ["/privacy", "/j/000000", "/j?code=12", "/rien"] {
            let r = https(&relay, &pki.roots, DOMAIN, "GET", path, &[]).await.unwrap();
            assert!(r.body.contains("/assets/relais.css?v=") && !r.body.contains("style="), "{path}");
            assert_eq!(r.headers.get("content-security-policy").unwrap().to_str().unwrap(), if path.starts_with("/j") { home_policy.as_str() } else { kybernow_relay::web::PAGE_POLICY }, "{path}");
        }
        // Ni les métriques ni la santé n'ont de politique de page : ce sont des réponses JSON.
        let health = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/health", &[]).await.unwrap();
        assert!(health.headers.get("content-security-policy").is_none());
    })
    .await
    .expect("délai");
}

/// Navigateur chiffré de bout en bout (docs/relais.md, STWIN-17) : le relais annonce la zone, fait
/// passer le TLS de `<id>.station.share.test` tel quel jusqu'à la Station (le navigateur ne connaît que
/// l'autorité de la Station, pas celle du relais), et ses liens y mènent quand la Station est prête.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn navigateur_de_bout_en_bout() {
    timeout(T * 2, async {
        let pki = pki();
        // Port public 443 : la zone n'est annoncée qu'ainsi (défi TLS-ALPN-01).
        let relay = relay(&pki, |c| c.public_port = Some(443)).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy { browser_tls: true, ..Policy::default() });
        station.joined().await;
        let mut zone = station.agent.subscribe_tls_zone();
        timeout(T, zone.wait_for(|z| z.is_some())).await.expect("zone annoncée").unwrap();
        assert_eq!(station.agent.tls_zone().as_deref(), Some("station.share.test"));
        let name = format!("{}.station.{DOMAIN}", station.id());
        // Le navigateur ne fait confiance qu'à l'autorité de la Station : la négociation aboutit,
        // donc c'est la Station qui a répondu, pas le relais.
        let r = https(&relay, &station.station_roots, &name, "GET", "/link/?join=123456", &[]).await.unwrap();
        assert_eq!(r.status, 200, "{}", r.body);
        let echoed: serde_json::Value = serde_json::from_str(&r.body).unwrap();
        assert_eq!(echoed["headers"]["host"], name);
        let h = station.headers.lock().unwrap().iter().find(|h| h.kind == StreamKind::BrowserTls).cloned().expect("flux browser_tls");
        assert_eq!(h.host.as_deref(), Some(name.as_str()));
        assert_eq!(h.client.len(), 16);
        // Avec l'autorité du relais seule, rien : le relais n'a aucun certificat pour ce nom.
        assert!(https(&relay, &pki.roots, &name, "GET", "/", &[]).await.is_err());
        // L'ALPN du défi ACME passe aussi tel quel (la fausse Station ne propose que http/1.1 : refus TLS chez elle).
        let before = station.headers.lock().unwrap().iter().filter(|h| h.kind == StreamKind::BrowserTls).count();
        let tcp = TcpStream::connect(relay.addr).await.unwrap();
        let mut cfg = rustls::ClientConfig::builder_with_provider(kybernow_tunnel::tls::provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(station.station_roots.clone())
            .with_no_client_auth();
        cfg.alpn_protocols = vec![b"acme-tls/1".to_vec()];
        let _ = tokio_rustls::TlsConnector::from(std::sync::Arc::new(cfg)).connect(rustls::pki_types::ServerName::try_from(name.clone()).unwrap(), tcp).await;
        let after = station.headers.lock().unwrap().iter().filter(|h| h.kind == StreamKind::BrowserTls).count();
        assert_eq!(after, before + 1, "le défi va à la Station");
        // Les liens : l'ancien nom tant que la Station n'a pas son certificat, puis le nouveau.
        let code = station.agent.reserve(Some("515151")).await.unwrap();
        let j = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/j/{code}"), &[]).await.unwrap();
        assert_eq!(j.headers.get("location").unwrap().to_str().unwrap(), format!("https://{}.{DOMAIN}/link/?join={code}", station.id()));
        station.agent.admin_status(kybernow_tunnel::AdminInfo { tls_ready: true, ..Default::default() });
        let wanted = format!("https://{name}/link/?join={code}");
        let mut location = String::new();
        for _ in 0..50 {
            let j = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/j/{code}"), &[]).await.unwrap();
            location = j.headers.get("location").unwrap().to_str().unwrap().to_string();
            if location == wanted {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert_eq!(location, wanted);
        // L'ancien nom marche toujours (liens déjà donnés), déchiffré par le relais.
        let old = https(&relay, &pki.roots, &format!("{}.{DOMAIN}", station.id()), "GET", "/link/", &[]).await.unwrap();
        assert_eq!(old.status, 200);
        // Une Station absente : fermé (pas de page possible sans certificat).
        let absent = format!("{}.station.{DOMAIN}", kybernow_tunnel::id::station_id(b"absente"));
        assert!(https(&relay, &station.station_roots, &absent, "GET", "/", &[]).await.is_err());
    })
    .await
    .expect("délai");
}

/// Une Station d'avant la 0.11.8 (pas de `browser_tls`) : ni zone annoncée, ni passage ; et un
/// relais dont le port public n'est pas le 443 n'annonce rien.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bout_en_bout_seulement_si_annonce() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |c| c.public_port = Some(443)).await;
        let old = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        old.joined().await;
        let name = format!("{}.station.{DOMAIN}", old.id());
        assert!(https(&relay, &old.station_roots, &name, "GET", "/", &[]).await.is_err());
        assert!(old.headers.lock().unwrap().iter().all(|h| h.kind != StreamKind::BrowserTls));
        assert_eq!(old.agent.tls_zone(), None);
        // Même annoncé prêt, une Station sans `browser_tls` garde l'ancien nom dans les liens.
        old.agent.admin_status(kybernow_tunnel::AdminInfo { tls_ready: true, ..Default::default() });
        let code = old.agent.reserve(Some("525252")).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        let j = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/j/{code}"), &[]).await.unwrap();
        assert_eq!(j.headers.get("location").unwrap().to_str().unwrap(), format!("https://{}.{DOMAIN}/link/?join={code}", old.id()));
        // Port public autre que le 443 : pas de zone.
        let other = relay_on_8443(&pki).await;
        let s = fake_station(relay_addr(&other), pki.roots.clone(), false, Policy { browser_tls: true, ..Policy::default() });
        s.joined().await;
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert_eq!(s.agent.tls_zone(), None);
    })
    .await
    .expect("délai");
}

async fn relay_on_8443(pki: &Pki) -> kybernow_relay::Relay {
    relay(pki, |c| c.public_port = Some(8443)).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mandataire_du_navigateur() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let host = format!("{}.{DOMAIN}", station.id());
        let r = https(&relay, &pki.roots, &host, "GET", "/link/?join=123456", &[("x-forwarded-for", "6.6.6.6"), ("forwarded", "for=6.6.6.6")])
            .await
            .unwrap();
        assert_eq!(r.status, 200, "{}", r.body);
        let echoed: serde_json::Value = serde_json::from_str(&r.body).unwrap();
        assert_eq!(echoed["path"], "/link/");
        assert_eq!(echoed["headers"]["host"], host, "Host passé tel quel");
        assert!(echoed["headers"].get("x-forwarded-for").is_none());
        assert!(echoed["headers"].get("forwarded").is_none());
        let cookies: Vec<&str> = r.headers.get_all("set-cookie").iter().map(|v| v.to_str().unwrap()).collect();
        assert_eq!(cookies.len(), 2);
        assert!(cookies.iter().all(|c| !c.to_ascii_lowercase().contains("domain=")), "{cookies:?}");
        let h = station.headers.lock().unwrap().iter().find(|h| h.kind == StreamKind::AdminHttp).cloned().unwrap();
        assert_eq!(h.host.as_deref(), Some(host.as_str()));
        assert_eq!(h.ip.to_string(), "127.0.0.1");
        assert_eq!(h.client.len(), 16);
        // WebSocket : la connexion passe en écho après 101.
        let tcp = TcpStream::connect(relay.addr).await.unwrap();
        let mut cfg = rustls::ClientConfig::builder_with_provider(kybernow_tunnel::tls::provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(pki.roots.clone())
            .with_no_client_auth();
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        let mut tls = tokio_rustls::TlsConnector::from(std::sync::Arc::new(cfg))
            .connect(rustls::pki_types::ServerName::try_from(host.clone()).unwrap(), tcp)
            .await
            .unwrap();
        let req = format!(
            "GET /ws HTTP/1.1\r\nHost: {host}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        tls.write_all(req.as_bytes()).await.unwrap();
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            timeout(T, tls.read_exact(&mut byte)).await.expect("réponse 101").unwrap();
            head.push(byte[0]);
        }
        assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 101"), "{}", String::from_utf8_lossy(&head));
        tls.write_all(b"trame").await.unwrap();
        let mut back = [0u8; 5];
        timeout(T, tls.read_exact(&mut back)).await.expect("écho WebSocket").unwrap();
        assert_eq!(&back, b"trame");
        // Une Station absente : la page « ordinateur injoignable ».
        let absent = format!("{}.{DOMAIN}", kybernow_tunnel::id::station_id(b"absente"));
        let r = https(&relay, &pki.roots, &absent, "GET", "/link/?join=123456", &[("accept-language", "fr")]).await.unwrap();
        assert_eq!(r.status, 503);
        assert!(r.body.contains("éteint ou en veille") && r.body.contains(r#"href="/link/?join=123456""#), "« Réessayer » garde le code");
        let r = https(&relay, &pki.roots, &absent, "GET", "/link/?join=123456&lang=en", &[("accept-language", "fr")]).await.unwrap();
        assert!(r.body.contains(r#"<html lang="en""#) && r.body.contains(r#"href="/link/?lang=fr&amp;join=123456""#));
    })
    .await
    .expect("délai");
}

/// UDP perdu en route (un relais joignable seulement en TCP) : après 3 s
/// sans réponse de QUIC, la Station et l'app passent au repli TCP.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repli_tcp_quand_l_udp_ne_passe_pas() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        // Un faux relais : TCP vers le vrai, UDP avalé sans réponse.
        let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = tcp.local_addr().unwrap().port();
        let _udp_sink = std::net::UdpSocket::bind(("127.0.0.1", port)).unwrap();
        let target = relay.addr;
        tokio::spawn(async move {
            while let Ok((mut a, _)) = tcp.accept().await {
                tokio::spawn(async move {
                    if let Ok(mut b) = TcpStream::connect(target).await {
                        let _ = tokio::io::copy_bidirectional(&mut a, &mut b).await;
                    }
                });
            }
        });
        let addr = kybernow_tunnel::RelayAddr { host: "localhost".into(), port, pin: None };
        let station = fake_station(addr.clone(), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        assert_eq!(station.agent.transport(), Some(Transport::Tcp));
        let cfg = ClientConfig { relay: addr, station: station.id().into(), roots: Some(pki.roots.clone()), force_tcp: false, version: None, share_code: None, net: SystemNet::shared() };
        let tunnel = Tunnel::open(cfg).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        assert_eq!(tunnel.stats().transport, Some(Transport::Tcp));
        echo_through(&tunnel).await;
    })
    .await
    .expect("délai");
}

/// Le relais redémarre : la Station et l'app se reconnectent d'elles-mêmes,
/// et le même port local de Kyber sert de nouveau.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn le_relais_redemarre() {
    timeout(T * 3, async {
        let pki = pki();
        let first = relay(&pki, |_| {}).await;
        let listen = first.addr;
        let station = fake_station(relay_addr(&first), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let tunnel = Tunnel::open(client_cfg(&first, &pki, station.id(), false)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        let kyber = tunnel.listen_kyber(None).await.unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        udp.connect(kyber.addr()).await.unwrap();
        let mut buf = [0u8; 64];
        udp.send(b"un").await.unwrap();
        let n = timeout(T, udp.recv(&mut buf)).await.unwrap().unwrap();
        assert_eq!(&buf[..n], b"un");
        drop(first);
        // Même port : on attend qu'il se libère.
        let second = loop {
            let mut cfg = kybernow_relay::config::Config {
                domain: DOMAIN.into(),
                listen,
                cert: pki.cert.clone(),
                key: pki.key.clone(),
                ..Default::default()
            };
            cfg.metrics.listen = None;
            match kybernow_relay::start(cfg).await {
                Ok(r) => break r,
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        };
        station.joined().await;
        let mut got = None;
        for _ in 0..150 {
            udp.send(b"deux").await.unwrap();
            if let Ok(Ok(n)) = timeout(Duration::from_millis(200), udp.recv(&mut buf)).await {
                got = Some(buf[..n].to_vec());
                break;
            }
        }
        assert_eq!(got.as_deref(), Some(&b"deux"[..]));
        assert!(tunnel.stats().connected);
        drop(second);
    })
    .await
    .expect("délai");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn recherches_de_code_limitees() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        for _ in 0..10 {
            assert_eq!(https(&relay, &pki.roots, DOMAIN, "GET", "/v1/codes/111111", &[]).await.unwrap().status, 404);
        }
        let r = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/codes/111111", &[]).await.unwrap();
        assert_eq!(r.status, 429);
        assert!(r.body.contains("too_many"));
        assert!(r.headers.get("retry-after").is_some());
        let page = https(&relay, &pki.roots, DOMAIN, "GET", "/j/111111", &[("accept-language", "fr")]).await.unwrap();
        assert_eq!(page.status, 429);
        assert!(page.body.contains("Trop d’essais. Réessayez dans une minute."));
    })
    .await
    .expect("délai");
}

/// Un client occupé : une connexion vers Kyber relayée, gardée ouverte
/// (l'écho a répondu : le relais la compte).
async fn busy(tunnel: &Tunnel) -> (kybernow_tunnel::client::LocalListener, TcpStream) {
    let kyber = tunnel.listen_kyber(None).await.unwrap();
    let mut tcp = TcpStream::connect(kyber.addr()).await.unwrap();
    tcp.write_all(b"x").await.unwrap();
    let mut one = [0u8; 1];
    timeout(T, tcp.read_exact(&mut one)).await.expect("écho").unwrap();
    (kyber, tcp)
}

fn limit_hits(relay: &kybernow_relay::Relay, limit: &str) -> u64 {
    let metrics = relay.hub.metrics.render(&relay.hub.gauges());
    let key = format!("relay_limit_hits_total{{limit=\"{limit}\"}} ");
    metrics.lines().find_map(|l| l.strip_prefix(&key)).and_then(|n| n.trim().parse().ok()).unwrap_or(0)
}

fn too_many(r: Result<Tunnel, TunnelError>) {
    match r {
        Err(TunnelError::Refused(code, _)) => assert_eq!(code, kybernow_tunnel::msg::ErrorCode::TooMany),
        other => panic!("client accepté : {:?}", other.err()),
    }
}

/// Station pleine : le plus ancien client inactif cède sa place ; si tous
/// sont occupés, le nouveau est refusé (`too_many`).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn station_pleine_le_plus_ancien_inactif_cede_sa_place() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |c| {
            c.limits.clients_per_station = 2;
            c.limits.clients_per_station_per_ip = 8;
        })
        .await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let a = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        let _a_busy = busy(&a).await;
        let b = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        // Un troisième : b, inactif, lui cède sa place ; a, occupé, la garde.
        let c = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        assert_eq!(limit_hits(&relay, "client_yielded"), 1);
        b.close();
        let _c_busy = busy(&c).await;
        assert!(a.stats().connected);
        // Tous occupés : refusé.
        too_many(Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await);
        assert!(limit_hits(&relay, "clients_per_station") >= 1);
    })
    .await
    .expect("délai");
}

/// Deux clients d'une même Station par adresse ; un troisième n'entre qu'à
/// la place d'un inactif de la même adresse.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deux_clients_par_station_et_par_adresse() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        assert_eq!(relay.hub.cfg.limits.clients_per_station_per_ip, 2);
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let a = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        let a_busy = busy(&a).await;
        let b = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        let _b_busy = busy(&b).await;
        too_many(Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await);
        assert!(limit_hits(&relay, "clients_per_station_ip") >= 1);
        // a n'a plus rien en cours : il cède sa place au suivant.
        drop(a_busy);
        tokio::time::sleep(Duration::from_millis(300)).await;
        let _c = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        assert_eq!(limit_hits(&relay, "client_yielded"), 1);
        a.close();
    })
    .await
    .expect("délai");
}

/// Un client sans flux ni connexion pendant `client_idle_secs` est renvoyé ;
/// un client occupé reste.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn un_client_inactif_est_renvoye() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |c| c.limits.client_idle_secs = 1).await;
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        station.joined().await;
        let idle = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        let working = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        let _working_busy = busy(&working).await;
        assert_eq!(relay.hub.gauges().clients_app, 2);
        tokio::time::sleep(Duration::from_millis(1300)).await;
        relay.hub.sweep_idle_clients();
        assert_eq!(limit_hits(&relay, "client_idle"), 1);
        assert_eq!(relay.hub.gauges().clients_app, 1);
        idle.close();
        // L'occupé reste, même après le délai.
        tokio::time::sleep(Duration::from_millis(1300)).await;
        relay.hub.sweep_idle_clients();
        assert_eq!(limit_hits(&relay, "client_idle"), 1);
        assert!(working.stats().connected);
    })
    .await
    .expect("délai");
}

/// Des Stations (des clés neuves, gratuites) en rafale depuis une même
/// adresse : au-delà de `stations_per_minute_per_ip`, refusées (`too_many`),
/// même si elles se succèdent sans jamais dépasser quatre à la fois ; sans
/// quoi chacune garderait ses codes 120 s et une seule adresse finirait par
/// tenir une bonne part des codes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stations_en_rafale_depuis_une_adresse() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |c| c.limits.stations_per_minute_per_ip = 2).await;
        let a = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        a.joined().await;
        drop(a);
        let b = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        b.joined().await;
        let c = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        let mut rx = c.agent.subscribe();
        let state = timeout(T, rx.wait_for(|s| !matches!(s, kybernow_tunnel::AgentState::Connecting))).await.expect("réponse du relais").unwrap().clone();
        assert_eq!(state, kybernow_tunnel::AgentState::Unreachable { reason: "too_many".into() });
    })
    .await
    .expect("délai");
}

/// Un fil UDP entre un bout et le relais, qui perd ce que dit le relais tant
/// que `lost` est vrai.
async fn lossy_wire(relay: std::net::SocketAddr, lost: std::sync::Arc<std::sync::atomic::AtomicBool>) -> std::net::SocketAddr {
    let near = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let far = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    far.connect(relay).await.unwrap();
    let addr = near.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut up, mut down) = (vec![0u8; 65_536], vec![0u8; 65_536]);
        let mut peer = None;
        loop {
            tokio::select! {
                r = near.recv_from(&mut up) => if let Ok((n, from)) = r {
                    peer = Some(from);
                    let _ = far.send(&up[..n]).await;
                },
                r = far.recv(&mut down) => if let (Ok(n), Some(peer), false) = (r, peer, lost.load(std::sync::atomic::Ordering::SeqCst)) {
                    let _ = near.send_to(&down[..n], peer).await;
                },
            }
        }
    });
    addr
}

/// Le refus arrive toujours, même si le réseau perd les paquets qui le
/// portent : le relais ne ferme pas avant que l'autre bout l'ait lu. Fermer
/// dès le message écrit le perdait de temps en temps, et toujours ici. Un
/// bout refusé qui ne raccroche pas est coupé peu après.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn le_refus_arrive_avant_la_fermeture() {
    use kybernow_tunnel::Msg;
    use kybernow_tunnel::frame::{read_msg, write_msg};
    use kybernow_tunnel::msg::{ErrorCode, Hello};
    use kybernow_tunnel::quic::ALPN_CTL;
    use std::sync::atomic::{AtomicBool, Ordering};
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        let lost = std::sync::Arc::new(AtomicBool::new(false));
        let wire = lossy_wire(relay.addr, lost.clone()).await;
        let tls = kybernow_tunnel::tls::client_config(&relay_addr(&relay), Some(pki.roots.clone()), ALPN_CTL, None).unwrap();
        let cfg = quinn::ClientConfig::new(std::sync::Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(tls).unwrap()));
        let ep = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
        let conn = ep.connect_with(cfg, wire, "localhost").unwrap().await.unwrap();
        let (send, recv) = conn.open_bi().await.unwrap();
        let mut ctl = kybernow_tunnel::RelayStream::quic(send, recv);
        // Un client sans jeton : refusé, et les premiers paquets du refus se perdent.
        let hello: Hello = serde_json::from_value(serde_json::json!({ "v": 1, "role": "client" })).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        lost.store(true, Ordering::SeqCst);
        write_msg(&mut ctl, &Msg::Hello(hello)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        lost.store(false, Ordering::SeqCst);
        match read_msg(&mut ctl).await {
            Ok(Some(Msg::Error(e))) => assert_eq!(e.code, ErrorCode::BadRequest),
            other => panic!("refus attendu, reçu {other:?}"),
        }
        timeout(Duration::from_secs(5), conn.closed()).await.expect("un bout refusé qui ne raccroche pas est coupé");
    })
    .await
    .expect("délai");
}

/// Le refus arrive aussi par le repli TCP.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn le_refus_arrive_par_le_repli_tcp() {
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |c| c.limits.stations_per_minute_per_ip = 1).await;
        let first = fake_station(relay_addr(&relay), pki.roots.clone(), true, Policy::default());
        first.joined().await;
        for _ in 0..5 {
            let s = fake_station(relay_addr(&relay), pki.roots.clone(), true, Policy::default());
            let mut rx = s.agent.subscribe();
            let state = timeout(T, rx.wait_for(|s| !matches!(s, kybernow_tunnel::AgentState::Connecting))).await.expect("réponse du relais").unwrap().clone();
            assert_eq!(state, kybernow_tunnel::AgentState::Unreachable { reason: "too_many".into() });
        }
    })
    .await
    .expect("délai");
}

/// Un bout qui envoie des `ping` (ou des `status`) sans jamais lire les
/// réponses : la file de ses messages ne grossit pas sans fin dans le
/// relais, il est coupé. N'importe qui peut ouvrir une telle connexion
/// (sans Station, sans compte).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn un_bout_qui_ne_lit_pas_ses_reponses_est_coupe() {
    use kybernow_tunnel::frame::{encode, read_msg};
    use kybernow_tunnel::msg::{Hello, Msg, Role};
    use kybernow_tunnel::quic::ALPN_CTL;
    timeout(T * 2, async {
        let pki = pki();
        let relay = relay(&pki, |_| {}).await;
        // Une app « à la main » : une petite fenêtre de réception, jamais relue.
        let tls = kybernow_tunnel::tls::client_config(&relay_addr(&relay), Some(pki.roots.clone()), ALPN_CTL, None).unwrap();
        let mut cfg = quinn::ClientConfig::new(std::sync::Arc::new(quinn::crypto::rustls::QuicClientConfig::try_from(tls).unwrap()));
        let mut transport = quinn::TransportConfig::default();
        transport.stream_receive_window(quinn::VarInt::from_u32(2048));
        transport.receive_window(quinn::VarInt::from_u32(4096));
        cfg.transport_config(std::sync::Arc::new(transport));
        let ep = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
        let conn = ep.connect_with(cfg, relay.addr, "localhost").unwrap().await.unwrap();
        let (mut send, mut recv) = conn.open_bi().await.unwrap();
        let hello = Hello {
            v: 1,
            role: Role::Client,
            station: None,
            token: Some(kybernow_tunnel::id::new_token()),
            admin_fp: None,
            sig: None,
            codes: vec![],
            version: None,
            admin_lan: Vec::new(),
            remote_admin: false,
            browser_tls: false,
            tls_ready: false,
            device: None,
            share_code: None,
            observe: false,
        };
        send.write_all(&encode(&Msg::Hello(hello))).await.unwrap();
        assert!(matches!(read_msg(&mut recv).await.unwrap(), Some(Msg::Welcome(_))));
        // Des `ping` par milliers, aucune réponse lue ; le flux reste ouvert.
        let flood = tokio::spawn(async move {
            for n in 0..50_000u64 {
                if send.write_all(&encode(&Msg::Ping { n })).await.is_err() {
                    return;
                }
            }
            std::future::pending::<()>().await;
            drop(send);
        });
        let closed = timeout(Duration::from_secs(10), conn.closed()).await;
        assert!(
            matches!(&closed, Ok(quinn::ConnectionError::ApplicationClosed(c)) if c.reason.as_ref() == b"messages non lus"),
            "la connexion qui ne lit pas ses réponses reste ouverte : {closed:?}"
        );
        flood.abort();
    })
    .await
    .expect("délai");
}

/// Les comptes (docs/comptes.md, lot 1a) : coupés par défaut (`/compte` introuvable),
/// sinon servis en GET et en POST sur le site du relais seulement.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn comptes_sur_le_relais() {
    timeout(T * 3, async {
        let pki = pki();
        // Coupés : 404, en GET comme en POST, comme avant.
        let off = relay(&pki, |_| {}).await;
        assert!(off.hub.accounts.is_none());
        assert_eq!(https(&off, &pki.roots, DOMAIN, "GET", "/compte/connexion", &[]).await.unwrap().status, 404);
        // « Un autre relais… » d'une app : la page le dit, et le retour vers l'app porte
        // `erreur=sans_comptes` (avec son `etat`, nettoyé) ; sans `retour` de l'app, pas de bouton.
        let ask = "/compte/connexion?appareil=Mac&retour=kybernow%3A%2F%2Fcompte&etat=abc-123&code_challenge=x&code_challenge_method=S256&lang=fr";
        let r = https(&off, &pki.roots, DOMAIN, "GET", ask, &[]).await.unwrap();
        assert_eq!(r.status, 404);
        assert!(r.body.contains("Ce relais n’a pas de comptes"), "{}", r.body);
        assert!(r.body.contains(r#"href="kybernow://compte?erreur=sans_comptes&amp;etat=abc-123""#), "{}", r.body);
        let odd = "/compte/connexion?retour=kybernow%3A%2F%2Fcompte&etat=%3Cb%3E&lang=en";
        let r = https(&off, &pki.roots, DOMAIN, "GET", odd, &[]).await.unwrap();
        assert!(r.body.contains("This relay has no accounts") && r.body.contains(r#"href="kybernow://compte?erreur=sans_comptes""#), "{}", r.body);
        for path in ["/compte", "/compte/connexion?retour=https%3A%2F%2Fexemple.org", "/tv"] {
            let r = https(&off, &pki.roots, DOMAIN, "GET", path, &[]).await.unwrap();
            assert!(r.status == 404 && r.body.contains("RELAY_ACCOUNTS=on") && !r.body.contains("kybernow://"), "{path}");
        }
        assert_eq!(https(&off, &pki.roots, DOMAIN, "POST", "/compte/connexion", &[]).await.unwrap().status, 405);
        // Sans comptes, pas de conditions ; `/confidentialite` reste la page de toujours.
        assert_eq!(https(&off, &pki.roots, DOMAIN, "GET", "/conditions", &[]).await.unwrap().status, 404);
        assert!(!https(&off, &pki.roots, DOMAIN, "GET", "/confidentialite", &[]).await.unwrap().body.contains("legal-draft"));
        drop(off);

        let dir = pki.dir.join("comptes");
        let relay = relay(&pki, |cfg| {
            cfg.accounts.enabled = true;
            cfg.accounts.database = dir.join("accounts.db");
            cfg.accounts.secret_key = dir.join("secret.key");
        })
        .await;
        let accounts = relay.hub.accounts.clone().expect("comptes ouverts");
        assert!(dir.join("secret.key").exists(), "clé créée au premier démarrage");
        accounts.add_verified("ana@exemple.org", "Ana", "cheval agrafe pile").unwrap();
        let page = https(&relay, &pki.roots, DOMAIN, "GET", "/compte/connexion", &[("accept-language", "fr-FR")]).await.unwrap();
        assert_eq!(page.status, 200);
        assert!(page.body.contains("Se connecter") && !page.body.contains("/compte/inscription"), "sans SMTP, pas d’inscription");
        assert!(page.headers.get("content-security-policy").unwrap().to_str().unwrap().contains("form-action 'self'"));
        // Une page de compte et ses renvois ne sont tenus par aucune autre fenêtre.
        for path in ["/compte/connexion", "/compte", "/compte/ordinateurs"] {
            let r = https(&relay, &pki.roots, DOMAIN, "GET", path, &[]).await.unwrap();
            assert_eq!(r.headers.get("cross-origin-opener-policy").map(|v| v.to_str().unwrap()), Some("same-origin"), "{path}");
        }
        let set: Vec<String> = page.headers.get_all("set-cookie").iter().map(|v| v.to_str().unwrap().to_string()).collect();
        let csrf_cookie = set.iter().find(|c| c.starts_with("__Host-kn_csrf=")).expect("cookie CSRF");
        assert!(csrf_cookie.contains("Secure") && csrf_cookie.contains("HttpOnly") && csrf_cookie.contains("SameSite=Lax"));
        let csrf_value = csrf_cookie.split(';').next().unwrap().to_string();
        let token = page.body.split(r#"name="csrf" value=""#).nth(1).unwrap().split('"').next().unwrap().to_string();
        let form = |extra: &str| format!("csrf={token}&{extra}");
        let headers = [("content-type", "application/x-www-form-urlencoded"), ("cookie", csrf_value.as_str()), ("sec-fetch-site", "same-origin")];
        // Un formulaire qui n'en est pas un, ou trop gros : refusé avant d'être lu.
        let not_form = https_body(&relay, &pki.roots, DOMAIN, "POST", "/compte/connexion", &[("cookie", csrf_value.as_str())], "{}").await.unwrap();
        assert_eq!(not_form.status, 415);
        let big = form(&format!("email={}", "a".repeat(20_000)));
        assert_eq!(https_body(&relay, &pki.roots, DOMAIN, "POST", "/compte/connexion", &headers, &big).await.unwrap().status, 413);
        // D'un autre site (une Station, du même site mais d'une autre origine) : refusé.
        let station = [("content-type", "application/x-www-form-urlencoded"), ("cookie", csrf_value.as_str()), ("sec-fetch-site", "same-site")];
        let body = form("email=ana%40exemple.org&password=cheval+agrafe+pile");
        assert_eq!(https_body(&relay, &pki.roots, DOMAIN, "POST", "/compte/connexion?lang=fr", &station, &body).await.unwrap().status, 403);
        // Se connecter : une session, puis la page du compte.
        let r = https_body(&relay, &pki.roots, DOMAIN, "POST", "/compte/connexion?lang=fr", &headers, &body).await.unwrap();
        assert_eq!(r.status, 303);
        assert_eq!(r.headers.get("location").unwrap(), "/compte/ordinateurs?lang=fr");
        let session = r.headers.get_all("set-cookie").iter().map(|v| v.to_str().unwrap()).find(|c| c.starts_with("__Host-kn_session=")).unwrap().to_string();
        assert!(session.contains("; Path=/; Secure; HttpOnly; SameSite=Lax"));
        let cookies = format!("{csrf_value}; {}", session.split(';').next().unwrap());
        let page = https(&relay, &pki.roots, DOMAIN, "GET", "/compte?lang=fr", &[("cookie", cookies.as_str())]).await.unwrap();
        assert_eq!(page.status, 200);
        assert!(page.body.contains("ana@exemple.org") && page.body.contains("Cette session"));
        // Lot 1b : le script des passkeys, permis sur ces pages seulement, servi par le relais.
        assert!(page.headers.get("content-security-policy").unwrap().to_str().unwrap().contains("script-src 'self'"));
        let script = page.body.split("<script src=\"").nth(1).unwrap().split('"').next().unwrap().to_string();
        let js = https(&relay, &pki.roots, DOMAIN, "GET", &script, &[]).await.unwrap();
        assert_eq!(js.status, 200);
        assert_eq!(js.headers.get("content-type").unwrap(), "text/javascript; charset=utf-8");
        assert!(js.body.contains("navigator.credentials"));
        // L'export des données : un fichier JSON à télécharger.
        let export_headers = [("content-type", "application/x-www-form-urlencoded"), ("cookie", cookies.as_str()), ("sec-fetch-site", "same-origin")];
        let export = https_body(&relay, &pki.roots, DOMAIN, "POST", "/compte/export?lang=fr", &export_headers, &form("")).await.unwrap();
        assert_eq!(export.status, 200);
        assert_eq!(export.headers.get("content-type").unwrap(), "application/json; charset=utf-8");
        assert_eq!(export.headers.get("content-disposition").unwrap(), "attachment; filename=\"kybernow-compte.json\"");
        assert!(export.body.contains("\"email\": \"ana@exemple.org\""));
        // Les textes juridiques, en brouillon, à côté des comptes.
        for path in ["/conditions?lang=fr", "/confidentialite?lang=en"] {
            let page = https(&relay, &pki.roots, DOMAIN, "GET", path, &[]).await.unwrap();
            assert_eq!(page.status, 200, "{path}");
            assert!(page.body.contains("legal-draft"), "{path}");
            assert!(!page.headers.get("content-security-policy").unwrap().to_str().unwrap().contains("script-src"), "{path}");
        }
        // Les pages d'une Station ne passent jamais par les comptes.
        let id = kybernow_tunnel::id::station_id(b"absente");
        let other = https(&relay, &pki.roots, &format!("{id}.{DOMAIN}"), "GET", "/compte", &[]).await.unwrap();
        assert!(!other.body.contains("Se connecter"));
        // Les autres pages restent en GET seulement.
        assert_eq!(https(&relay, &pki.roots, DOMAIN, "POST", "/", &[]).await.unwrap().status, 405);
    })
    .await
    .expect("délai");
}

/// Le rattachement (docs/comptes.md, lot 2) de bout en bout : une fausse Station
/// demande un code par sa connexion de contrôle, la personne confirme dans la
/// console, la Station reçoit `attached` et ses clés ; un appareil connecté
/// obtient un jeton d'accès que ces clés vérifient ; « Détacher » dans Admin
/// efface le lien chez le relais.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rattacher_une_station_par_sa_connexion_de_controle() {
    use kybernow_tunnel::access::{KeySet, Use, Verifier};
    timeout(T * 3, async {
        let pki = pki();
        // Un relais sans comptes refuse le code.
        let off = relay(&pki, |_| {}).await;
        let lone = fake_station(
            relay_addr(&off),
            pki.roots.clone(),
            false,
            Policy::default(),
        );
        lone.joined().await;
        match lone.agent.attach_code("PC").await {
            Err(TunnelError::Refused(code, _)) => {
                assert_eq!(code, kybernow_tunnel::msg::ErrorCode::NoAccounts)
            }
            other => panic!("code donné sans comptes : {other:?}"),
        }
        assert_eq!(
            https(&off, &pki.roots, DOMAIN, "GET", "/v1/keys", &[])
                .await
                .unwrap()
                .status,
            404
        );
        drop(lone);
        drop(off);

        let dir = pki.dir.join("comptes-lot2");
        let relay = relay(&pki, |cfg| {
            cfg.accounts.enabled = true;
            cfg.accounts.database = dir.join("accounts.db");
            cfg.accounts.secret_key = dir.join("secret.key");
        })
        .await;
        assert!(
            dir.join("signing.key").exists(),
            "clé de signature créée à côté de la clé des comptes"
        );
        let accounts = relay.hub.accounts.clone().unwrap();
        accounts
            .add_verified("ana@exemple.org", "Ana", "cheval agrafe pile")
            .unwrap();
        let keys = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/keys", &[])
            .await
            .unwrap();
        assert_eq!(keys.status, 200);
        let published: KeySet = serde_json::from_str(&keys.body).unwrap();
        assert_eq!(published.valid().len(), 1);

        let station = fake_station(
            relay_addr(&relay),
            pki.roots.clone(),
            false,
            Policy::default(),
        );
        station.joined().await;
        let attach = station.agent.attach_code("PC du salon").await.unwrap();
        let port = relay.addr.port();
        assert!(
            attach
                .url
                .starts_with(&format!("https://{DOMAIN}:{port}/compte/rattacher?code=")),
            "{}",
            attach.url
        );
        assert_eq!(attach.expires, Duration::from_secs(15 * 60));
        let path = attach
            .url
            .split_once(&format!(":{port}"))
            .unwrap()
            .1
            .to_string();

        // Dans le navigateur : se connecter, puis confirmer « Rattacher PC du salon ».
        let page = https(
            &relay,
            &pki.roots,
            DOMAIN,
            "GET",
            "/compte/connexion?lang=fr",
            &[],
        )
        .await
        .unwrap();
        let cookie_of = |r: &Http, name: &str| {
            r.headers
                .get_all("set-cookie")
                .iter()
                .map(|v| v.to_str().unwrap())
                .find(|c| c.starts_with(name))
                .map(|c| c.split(';').next().unwrap().to_string())
        };
        let csrf_cookie = cookie_of(&page, "__Host-kn_csrf=").unwrap();
        let csrf = page
            .body
            .split(r#"name="csrf" value=""#)
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap()
            .to_string();
        let form_headers = |cookies: &str| -> [(&'static str, String); 3] {
            [
                ("content-type", "application/x-www-form-urlencoded".into()),
                ("cookie", cookies.into()),
                ("sec-fetch-site", "same-origin".into()),
            ]
        };
        let h = form_headers(&csrf_cookie);
        let h = h.each_ref().map(|(k, v)| (*k, v.as_str()));
        let r = https_body(
            &relay,
            &pki.roots,
            DOMAIN,
            "POST",
            "/compte/connexion?lang=fr",
            &h,
            &format!("csrf={csrf}&email=ana%40exemple.org&password=cheval+agrafe+pile"),
        )
        .await
        .unwrap();
        assert_eq!(r.status, 303);
        let cookies = format!(
            "{csrf_cookie}; {}",
            cookie_of(&r, "__Host-kn_session=").unwrap()
        );
        let page = https(
            &relay,
            &pki.roots,
            DOMAIN,
            "GET",
            &format!("{path}&lang=fr"),
            &[("cookie", cookies.as_str())],
        )
        .await
        .unwrap();
        assert_eq!(page.status, 200);
        assert!(page.body.contains("Rattacher PC du salon"));
        let h = form_headers(&cookies);
        let h = h.each_ref().map(|(k, v)| (*k, v.as_str()));
        let r = https_body(
            &relay,
            &pki.roots,
            DOMAIN,
            "POST",
            "/compte/rattacher?lang=fr",
            &h,
            &format!("csrf={csrf}&code={}&action=rattacher", attach.code),
        )
        .await
        .unwrap();
        assert_eq!(r.status, 200);
        assert!(
            r.body.contains("Admin l’affiche déjà"),
            "la Station est connectée"
        );

        // La Station reçoit `attached` par sa connexion de contrôle.
        let got = async {
            loop {
                if let Some(a) = station.attached.lock().unwrap().first().cloned() {
                    return a;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        let attached = timeout(T, got).await.expect("attached");
        assert_eq!(attached.relay, format!("{DOMAIN}:{port}"));
        assert_eq!(attached.keys, published.keys);
        assert_eq!(attached.owner.email.as_deref(), Some("ana@exemple.org"));
        // Reconnectée, elle redemande où elle en est.
        assert!(station.agent.attach_status());
        timeout(T, async {
            while station.attached.lock().unwrap().len() < 2 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("attached en réponse à attach_status");

        // Un appareil du compte : un jeton d'accès vérifié par les clés épinglées.
        let account = accounts
            .db()
            .account_by_email("ana@exemple.org")
            .unwrap()
            .unwrap();
        let device = accounts
            .open_device(&account, "iPad de Léa", "app")
            .unwrap();
        let bearer = format!("Bearer {}", device["token"].as_str().unwrap());
        let list = https(
            &relay,
            &pki.roots,
            DOMAIN,
            "GET",
            "/v1/computers",
            &[("authorization", bearer.as_str())],
        )
        .await
        .unwrap();
        assert_eq!(list.status, 200);
        assert!(list.body.contains(station.id()) && list.body.contains("\"online\":true"));
        let body = format!(r#"{{"station":"{}"}}"#, station.id());
        let access = https_body(
            &relay,
            &pki.roots,
            DOMAIN,
            "POST",
            "/v1/access",
            &[
                ("authorization", bearer.as_str()),
                ("content-type", "application/json"),
            ],
            &body,
        )
        .await
        .unwrap();
        assert_eq!(access.status, 200, "{}", access.body);
        let token: serde_json::Value = serde_json::from_str(&access.body).unwrap();
        let verifier = Verifier::new(&attached.relay, station.id(), &attached.keys);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let claims = verifier
            .verify(token["token"].as_str().unwrap(), now, Use::Reusable)
            .expect("jeton vérifié par la Station");
        assert_eq!(claims.account, attached.account);
        assert_eq!(
            https_body(
                &relay,
                &pki.roots,
                DOMAIN,
                "POST",
                "/v1/access",
                &[("content-type", "application/json")],
                &body
            )
            .await
            .unwrap()
            .status,
            401
        );

        // « Détacher » dans Admin : le relais oublie le lien.
        assert!(station.agent.detach());
        timeout(T, async {
            while accounts.db().station(station.id()).unwrap().is_some() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("détachée chez le relais");
        assert!(station.agent.attach_status());
        timeout(T, async {
            while station.detached.load(std::sync::atomic::Ordering::Relaxed) == 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("detached en réponse à attach_status");

        // Lot 5 : un jeton d'enrôlement d'organisation, présenté par la connexion de contrôle.
        let org = accounts.db().create_org("Les Lignes Claires", kybernow_relay::accounts::orgs::Kind::Team, account.id, 0).unwrap();
        let token = kybernow_relay::accounts::orgs::new_enroll_token();
        let hash = kybernow_relay::accounts::token_hash(&token);
        let far = i64::MAX / 2;
        accounts
            .db()
            .create_enroll_token(org.id, "Postes", &hash, &token[..9], 1, None, false, &Default::default(), None, account.id, 0, far)
            .unwrap();
        match station.agent.enroll("kne_inconnu", "GRAPH-01").await {
            Err(TunnelError::Refused(code, Some(why))) => {
                assert_eq!((code, why.as_str()), (kybernow_tunnel::msg::ErrorCode::EnrollRefused, "unknown"))
            }
            other => panic!("jeton inconnu accepté : {other:?}"),
        }
        let enrolled = station.agent.enroll(&token, "GRAPH-01").await.expect("enrôlée");
        assert_eq!(enrolled.owner.kind, "organization");
        assert_eq!(enrolled.owner.id, org.public_id);
        assert_eq!(enrolled.keys, published.keys);
        let row = accounts.db().station(station.id()).unwrap().unwrap();
        assert_eq!((row.org, row.name.as_str()), (Some(org.id), "GRAPH-01"));
    })
    .await
    .expect("délai");
}

/// Relais privé, appareils approuvés (docs/relais-prive-et-sso.md, 3) : la Station puis l'app
/// attendent l'accord du gestionnaire ; un refus se dit ; l'invité d'un partage passe par son code.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn appareils_approuves() {
    use kybernow_relay::approval::Status;
    use kybernow_tunnel::msg::ErrorCode;
    timeout(T * 6, async {
        let pki = pki();
        let db = pki.dir.join("appareils.db");
        let relay = relay(&pki, |cfg| {
            cfg.access.approval = true;
            cfg.access.database = db.clone();
        })
        .await;
        let approvals = relay.hub.approvals.get().unwrap().clone();
        let health = https(&relay, &pki.roots, DOMAIN, "GET", "/v1/health", &[]).await.unwrap();
        assert!(health.body.contains("\"approval\":true"), "{}", health.body);
        // La Station attend : son code, d'après la clé de son certificat, est noté.
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        let code = loop {
            if let Some(d) = approvals.list().unwrap().into_iter().find(|d| d.kind == "station") {
                break d.code;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        assert!(kybernow_tunnel::device::normalize_code(&code).is_some(), "{code}");
        assert!(!station.agent.state().is_joined());
        assert!(approvals.decide(&code, Status::Accepted, 0).unwrap());
        station.joined().await;
        // Une app d'avant, sans clé : refusée, sans code.
        match Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await {
            Err(TunnelError::Refused(ErrorCode::ApprovalPending, m)) => assert_eq!(m.as_deref(), Some("")),
            other => panic!("{other:?}"),
        }
        // L'app avec sa clé : en attente, avec son code ; acceptée, elle passe.
        assert!(kybernow_tunnel::device::set_local(&kybernow_tunnel::device::DeviceKey::new_seed(), "PC de l’accueil"));
        let mine = kybernow_tunnel::device::local_code().unwrap();
        match Tunnel::open(client_cfg(&relay, &pki, station.id(), true)).await {
            Err(TunnelError::Refused(ErrorCode::ApprovalPending, m)) => assert_eq!(m.as_deref(), Some(mine.as_str())),
            other => panic!("{other:?}"),
        }
        let d = approvals.list().unwrap().into_iter().find(|d| d.code == mine).unwrap();
        assert_eq!((d.kind.as_str(), d.name.as_str()), ("app", "PC de l’accueil"));
        approvals.decide(&mine, Status::Accepted, 0).unwrap();
        let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
        assert!(tunnel.wait_station(T).await);
        echo_through(&tunnel).await;
        drop(tunnel);
        // Refusée : le refus et le code.
        approvals.decide(&mine, Status::Denied, 0).unwrap();
        match Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await {
            Err(TunnelError::Refused(ErrorCode::ApprovalDenied, m)) => assert_eq!(m.as_deref(), Some(mine.as_str())),
            other => panic!("{other:?}"),
        }
        // L'invité d'un partage : un code actif de cette Station le fait passer ; un faux code, non.
        let share = station.agent.reserve(None).await.unwrap();
        let mut cfg = client_cfg(&relay, &pki, station.id(), false);
        cfg.share_code = Some(share);
        let guest = Tunnel::open(cfg).await.unwrap();
        assert!(guest.wait_station(T).await);
        let mut cfg = client_cfg(&relay, &pki, station.id(), false);
        cfg.share_code = Some("000000".into());
        assert!(matches!(Tunnel::open(cfg).await, Err(TunnelError::Refused(ErrorCode::ApprovalDenied, _))), "retombe sur la clé, refusée");
        // « Demander l'accès » sans tunnel : une autre clé, signée pour ce relais et cette heure.
        let other = kybernow_tunnel::device::DeviceKey::from_seed(&kybernow_tunnel::device::DeviceKey::new_seed()).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let ask = serde_json::json!({ "at": now, "proof": other.request_proof(DOMAIN, now, "iPad de l’accueil") }).to_string();
        let r = https_body(&relay, &pki.roots, DOMAIN, "POST", "/v1/appareils", &[], &ask).await.unwrap();
        assert_eq!(r.status, 200, "{}", r.body);
        assert!(r.body.contains(&format!("\"code\":\"{}\"", other.code())) && r.body.contains("\"status\":\"pending\""), "{}", r.body);
        let r = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/v1/appareils/{}", other.code()), &[]).await.unwrap();
        assert!(r.body.contains("pending"), "{}", r.body);
        approvals.decide(&other.code(), Status::Accepted, 0).unwrap();
        let r = https(&relay, &pki.roots, DOMAIN, "GET", &format!("/v1/appareils/{}", other.code().to_lowercase()), &[]).await.unwrap();
        assert!(r.body.contains("accepted"), "{}", r.body);
        // Une vieille demande, une autre heure : refusée.
        let old = serde_json::json!({ "at": now - 900, "proof": other.request_proof(DOMAIN, now - 900, "x") }).to_string();
        assert_eq!(https_body(&relay, &pki.roots, DOMAIN, "POST", "/v1/appareils", &[], &old).await.unwrap().status, 403);
        // La page du gestionnaire : le mot de passe d'abord.
        let r = https(&relay, &pki.roots, DOMAIN, "GET", "/gestion?lang=fr", &[]).await.unwrap();
        assert!(r.status == 200 && r.body.contains("Mot de passe du gestionnaire"), "{}", r.body);
    })
    .await
    .unwrap();
}

/// Un compte supprimé efface la famille dont il était le seul membre : ses ordinateurs l'apprennent,
/// tout de suite s'ils sont connectés, à leur retour s'ils étaient éteints.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn famille_effacee_ordinateurs_prevenus() {
    use kybernow_relay::accounts::orgs::{Kind, Role};
    use std::sync::atomic::Ordering::Relaxed;
    timeout(T * 3, async {
        let pki = pki();
        let dir = pki.dir.join("comptes-effaces");
        let relay = relay(&pki, |cfg| {
            cfg.accounts.enabled = true;
            cfg.accounts.database = dir.join("accounts.db");
            cfg.accounts.secret_key = dir.join("secret.key");
        })
        .await;
        let accounts = relay.hub.accounts.clone().unwrap();
        accounts.add_verified("ana@exemple.org", "Ana", "cheval agrafe pile").unwrap();
        accounts.add_verified("lea@exemple.org", "Léa", "cheval agrafe pile").unwrap();
        let start = || fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        let (own, family, team) = (start(), start(), start());
        for s in [&own, &family, &team] {
            s.joined().await;
        }
        let asleep = std::sync::Arc::new(kybernow_tunnel::identity::StationIdentity::generate().unwrap());
        let ana = {
            let db = accounts.db();
            let ana = db.account_by_email("ana@exemple.org").unwrap().unwrap();
            let lea = db.account_by_email("lea@exemple.org").unwrap().unwrap();
            let alone = db.create_org("Famille Martin", Kind::Family, ana.id, 0).unwrap();
            let shared = db.create_org("Atelier", Kind::Team, ana.id, 0).unwrap();
            db.set_member(shared.id, lea.id, Role::Member, 0).unwrap();
            db.attach_station(own.id(), "Portable", ana.id, ana.id, 0).unwrap();
            db.attach_station_to_org(family.id(), "PC du salon", alone.id, Some(ana.id), None, 0).unwrap();
            db.attach_station_to_org(asleep.id(), "PC éteint", alone.id, Some(ana.id), None, 0).unwrap();
            db.attach_station_to_org(team.id(), "Rendu", shared.id, Some(ana.id), None, 0).unwrap();
            ana
        };
        assert!(accounts.erase_account(&ana).unwrap());
        while own.detached.load(Relaxed) == 0 || family.detached.load(Relaxed) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        // L'ordinateur éteint revient : la Station demande où elle en est, comme à chaque connexion.
        let back = fake_station_with(asleep, relay_addr(&relay), pki.roots.clone(), false, Policy::default());
        back.joined().await;
        assert_eq!(back.detached.load(Relaxed), 0);
        assert!(back.agent.attach_status());
        while back.detached.load(Relaxed) == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        // L'équipe a un nouveau propriétaire : son ordinateur reste rattaché.
        assert_eq!(team.detached.load(Relaxed), 0);
        assert!(accounts.db().station(team.id()).unwrap().is_some());
    })
    .await
    .expect("délai");
}

/// L'écran dans un navigateur, par la vraie connexion de contrôle (docs/ouvrir-dans-le-navigateur.md) :
/// l'état donné par la Station, ses demandes, le changement qui la prévient, et des limites à part.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn l_ecran_dans_un_navigateur_par_la_connexion_de_controle() {
    use kybernow_relay::accounts::screens::ScreenRow;
    use kybernow_tunnel::access::Rights;
    use kybernow_tunnel::msg::{ErrorCode, ScreenAsk, ScreenStatus};
    use kybernow_tunnel::screen::{Aim, ScreenVerifier};
    use kybernow_tunnel::station::AdminInfo;
    timeout(T * 3, async {
        let pki = pki();
        // Un relais sans comptes : une réponse, et rien à ouvrir.
        let off = relay(&pki, |_| {}).await;
        let lone = fake_station(relay_addr(&off), pki.roots.clone(), false, Policy::default());
        lone.joined().await;
        let ask = |id: &str, account: &str| vec![ScreenAsk { id: id.into(), account: account.into(), browser: "nav_1".into() }];
        for refused in [lone.agent.people().await.err(), lone.agent.screen_renew(ask("n", "acc")).await.err()] {
            assert!(matches!(refused, Some(TunnelError::Refused(ErrorCode::NoAccounts, _))), "{refused:?}");
        }
        drop((lone, off));

        let dir = pki.dir.join("comptes-ecran");
        let relay = relay(&pki, |cfg| {
            cfg.accounts.enabled = true;
            cfg.accounts.database = dir.join("accounts.db");
            cfg.accounts.secret_key = dir.join("secret.key");
        })
        .await;
        let accounts = relay.hub.accounts.clone().unwrap();
        let ana = accounts.add_verified("ana@exemple.org", "Ana", "cheval agrafe pile").unwrap();
        let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy { browser_tls: true, ..Policy::default() });
        station.joined().await;
        let id = station.id().to_string();
        assert_eq!(accounts.stations.screen(&id), None, "elle n'a rien dit");
        let say = |state: &str| station.agent.admin_status(AdminInfo { tls_ready: true, screen: Some(ScreenStatus { open: "ready".into(), state: state.into(), since: Some(5), until: None, accounts: None }), ..AdminInfo::default() });
        let said = |state: &'static str| {
            let (accounts, id) = (accounts.clone(), id.clone());
            async move {
                while accounts.stations.screen(&id).is_none_or(|s| s.state != state) {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }
        };
        say("free");
        said("free").await;
        say("busy");
        said("busy").await;

        let now = accounts.now();
        let session = {
            let db = accounts.db();
            db.attach_station(&id, "PC", ana, ana, now).unwrap();
            db.create_session(b"session", ana, "Firefox", now, now + 3600, true).unwrap()
        };
        let me = accounts.public_account_id(ana);
        assert_eq!(station.agent.people().await.unwrap().0.into_iter().map(|p| p.account).collect::<Vec<_>>(), vec![me.clone()]);
        let account = accounts.db().account(ana).unwrap().unwrap();
        let row = ScreenRow { id: "ouverture".into(), station: id.clone(), account: ana, session: Some(session), browser: "nav_1".into(), device: "Firefox".into(), ip: None, opened_at: None };
        accounts.screen_open(&row, &account, &kybernow_tunnel::access::Right::ALL.into_iter().collect::<Rights>()).unwrap().expect("un jeton");
        let verifier = ScreenVerifier::new(&accounts.relay_name(), &id, &accounts.stations.keys.key_set().keys);
        let got = station.agent.screen_renew(ask("ouverture", &me)).await.unwrap();
        assert_eq!(verifier.verify(got[0].token.as_deref().unwrap(), Aim::Continue, "ouverture", now as u64).unwrap().account, me);
        assert!(station.agent.screen_opened(ask("ouverture", &me).remove(0)));

        // Le compte suspendu : la Station l'apprend sans attendre sa demande suivante.
        accounts.suspend("ana@exemple.org", true).unwrap();
        while station.checks.lock().unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(station.checks.lock().unwrap()[0].as_deref(), Some(me.as_str()));
        assert_eq!(station.agent.screen_renew(ask("ouverture", &me)).await.unwrap()[0].token, None);

        // La liste des personnes a sa limite, bien plus basse, et ne prend rien aux sessions.
        let mut lists = 1;
        while station.agent.people().await.is_ok() {
            lists += 1;
        }
        assert_eq!(lists, 6);
        station.agent.screen_renew(ask("ouverture", &me)).await.expect("à part");

        // Trop de demandes : une erreur, jamais « rien » ; et le rattachement garde les siennes.
        let mut refused = None;
        for _ in 0..80 {
            if let Err(e) = station.agent.screen_renew(ask("ouverture", &me)).await {
                refused = Some(e);
                break;
            }
        }
        assert!(matches!(refused, Some(TunnelError::Refused(ErrorCode::TooMany, _))), "{refused:?}");
        station.agent.attach_code("PC").await.expect("sa propre limite");

        // Partie : plus rien à dire de son écran.
        drop(station);
        while accounts.stations.online(&id) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert_eq!(accounts.stations.screen(&id), None);
    })
    .await
    .expect("délai");
}

/// Deux porteurs sur un même tunnel : chacun son point d'écoute, et la Station
/// sait à qui est chaque flux, en TCP comme en UDP. Le relais n'y touche pas,
/// et refuse un nom mal formé.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chaque_flux_dit_son_porteur() {
    let pki = pki();
    let relay = relay(&pki, |_| {}).await;
    let station = fake_station(relay_addr(&relay), pki.roots.clone(), false, Policy::default());
    station.joined().await;
    let tunnel = Tunnel::open(client_cfg(&relay, &pki, station.id(), false)).await.unwrap();
    assert!(tunnel.wait_station(T).await);
    for holder in [Some("session"), Some("ecran"), None] {
        let kyber = tunnel.listen_kyber(holder.map(str::to_string)).await.unwrap();
        let mut tcp = TcpStream::connect(kyber.addr()).await.unwrap();
        tcp.write_all(b"tcp").await.unwrap();
        let mut back = [0u8; 3];
        timeout(T, tcp.read_exact(&mut back)).await.expect("écho TCP").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        udp.connect(kyber.addr()).await.unwrap();
        udp.send(b"udp").await.unwrap();
        timeout(T, udp.recv(&mut back)).await.expect("écho UDP").unwrap();
        let told = station.headers.lock().unwrap().iter().rfind(|h| h.kind == StreamKind::KyberTcp).unwrap().holder.clone();
        assert_eq!(told.as_deref(), holder, "TCP");
        assert_eq!(station.flow_holders.lock().unwrap().last().unwrap().as_deref(), holder, "UDP");
    }
    let mut bad = tunnel.flow_to(tunnel.new_key(), None, Some("pas un nom".into()));
    match bad.receiver.ready().await {
        Err(TunnelError::FlowRefused(why)) => assert_eq!(why, "bad_request"),
        other => panic!("flux accepté : {other:?}"),
    }
}
