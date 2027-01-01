//! Le direct, côté Station : une offre à la demande d'Admin, la porte ouverte
//! aux seules adresses prouvées, la preuve de l'app, puis les mêmes flux que
//! par le relais.
//!
//! Admin seul décide ([`crate::station::Agent::direct_offer`]) ; retirer une
//! autorisation ferme le canal ([`crate::station::Agent::direct_close`]).

use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rustls::pki_types::PrivateKeyDer;
use tokio::time::timeout;

use super::link::{Ended, Ends, LOAD_AGAIN, LOAD_STEPS, Link};
use super::probe::{Search, Searches, check_proof, unhex};
use super::{ALPN_DIRECT, Port};
use crate::frame::{read_msg, write_msg};
use crate::identity::StationIdentity;
use crate::msg::Msg;
use crate::quic::{self, Kind};
use crate::transport::{Conn, RelayStream};

const HANDSHAKE: Duration = Duration::from_secs(5);
/// Recherches permises par heure : à la Station, à chaque compte, et à chaque appareil.
const SEARCHES_PER_HOUR: usize = 20;
const PER_ACCOUNT: usize = 10;
const PER_DEVICE: usize = 6;

/// Le rythme des recherches, tenu par la Station quoi qu'on lui demande. Un
/// appareil qui épuise sa part ne touche pas à celle des autres.
#[derive(Default)]
pub(crate) struct Budget(Mutex<VecDeque<(Instant, String, String)>>);

impl Budget {
    /// Une recherche de plus pour cet appareil de ce compte, si la précédente a
    /// au moins `every`. Le compte aussi : une app peut se faire une autre clé.
    pub fn take(&self, device: &str, account: &str, every: Duration) -> bool {
        let mut all = self.0.lock().unwrap();
        while all.front().is_some_and(|(t, ..)| t.elapsed() >= Duration::from_secs(3600)) {
            all.pop_front();
        }
        let mine = all.iter().filter(|(_, d, _)| d == device).count();
        let theirs = all.iter().filter(|(_, _, a)| a == account).count();
        if all.len() >= SEARCHES_PER_HOUR || mine >= PER_DEVICE || theirs >= PER_ACCOUNT || all.back().is_some_and(|(t, ..)| t.elapsed() < every) {
            return false;
        }
        all.push_back((Instant::now(), device.to_string(), account.to_string()));
        true
    }
}

/// Les adresses que cette app peut demander : en IPv4, celle que le relais lui
/// voit ; en IPv6, son réseau s'il la voit ainsi, sinon une seule.
pub(crate) fn may_ask(seen: IpAddr, asked: &[SocketAddr]) -> Vec<SocketAddr> {
    let seen = seen.to_canonical();
    let (mut v4, mut v6) = (Vec::new(), Vec::new());
    for a in asked {
        match (a.ip().to_canonical(), seen) {
            (IpAddr::V4(ip), IpAddr::V4(s)) if ip == s => v4.push(*a),
            (IpAddr::V6(ip), IpAddr::V6(s)) if ip.octets()[..8] == s.octets()[..8] => v6.push(*a),
            (IpAddr::V6(_), IpAddr::V4(_)) => v6.push(*a),
            _ => {}
        }
    }
    v6.truncate(1);
    v4.extend(v6);
    v4
}

/// La place du canal d'un client : ses flux la gardent, le canal y vient et en part.
#[derive(Default)]
pub(crate) struct Slot {
    link: Mutex<Option<Arc<Link>>>,
    pub search: Mutex<Option<Arc<Search>>>,
    /// Un de plus à chaque fermeture voulue : un canal qui s'installe pendant
    /// qu'un accès se retire le voit, et ne reste pas.
    closed: AtomicU64,
}

impl Slot {
    pub fn link(&self) -> Option<Arc<Link>> {
        self.link.lock().unwrap().clone()
    }

    pub fn turn(&self) -> u64 {
        self.closed.load(Ordering::SeqCst)
    }

    /// Installe ce canal, sauf si la place a été fermée depuis `turn`.
    fn install(&self, link: Arc<Link>, turn: u64) -> bool {
        let old = {
            let mut mine = self.link.lock().unwrap();
            if self.turn() != turn {
                return false;
            }
            mine.replace(link)
        };
        if let Some(old) = old {
            old.end(Ended::Asked);
        }
        true
    }

    pub fn close(&self) {
        let old = {
            let mut mine = self.link.lock().unwrap();
            self.closed.fetch_add(1, Ordering::SeqCst);
            mine.take()
        };
        if let Some(old) = old {
            old.end(Ended::Asked);
        }
    }
}

pub(crate) fn server_config(identity: &StationIdentity) -> Result<quinn::ServerConfig, String> {
    let auth = identity.client_auth();
    let key: PrivateKeyDer<'static> = auth.key.clone_key();
    let mut tls = rustls::ServerConfig::builder_with_provider(crate::tls::provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(auth.certs.clone(), key)
        .map_err(|e| e.to_string())?;
    tls.alpn_protocols = vec![ALPN_DIRECT.to_vec()];
    tls.send_tls13_tickets = 0;
    let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls).map_err(|e| e.to_string())?;
    let mut cfg = quinn::ServerConfig::with_crypto(Arc::new(crypto));
    cfg.transport_config(Arc::new(quic::transport(Kind::Direct, quic::CLIENT_KEEP_ALIVE)));
    cfg.migration(false);
    Ok(cfg)
}

/// Ce que l'agent donne à une connexion qui a prouvé qui elle est.
pub(crate) trait Host: Send + Sync + 'static {
    /// Prend la recherche (elle ne sert qu'une fois) : son client, sa place, et
    /// le tour de celle-ci ([`Slot::turn`]) pendant que la recherche valait.
    fn claim(&self, search: &Arc<Search>) -> Option<(String, Arc<Slot>, u64)>;
    fn ends(&self, client: &str) -> Arc<dyn Ends>;
    /// Un flux vers Admin : signes de vie et fin du direct seulement.
    fn admin(&self, client: &str, stream: RelayStream);
}

/// Les connexions qui arrivent sur ce socket, tant qu'une recherche court.
pub(crate) async fn accept(port: Port, searches: Arc<Searches>, host: Arc<dyn Host>) {
    while let Some(incoming) = port.endpoint.accept().await {
        if !searches.proven(crate::direct::plain(incoming.remote_address())) {
            incoming.ignore();
            continue;
        }
        tokio::spawn(serve(incoming, searches.clone(), host.clone(), port.clone()));
    }
}

async fn serve(incoming: quinn::Incoming, searches: Arc<Searches>, host: Arc<dyn Host>, port: Port) {
    let from = crate::direct::plain(incoming.remote_address());
    let opened = timeout(HANDSHAKE, async {
        let conn = incoming.await.ok()?;
        let (send, recv) = conn.accept_bi().await.ok()?;
        let mut ctl = RelayStream::quic(send, recv);
        let Ok(Some(Msg::DirectHello { id, proof })) = read_msg(&mut ctl).await else { return None };
        let search = unhex::<8>(&id).and_then(|id| searches.get(&id))?;
        let proof = STANDARD.decode(proof).ok()?;
        if !search.has_proven(from) || !check_proof(&conn, &search.secret, &search.id, &proof) {
            conn.close(0u32.into(), b"");
            return None;
        }
        let (client, slot, turn) = host.claim(&search)?;
        Some((conn, ctl, search, client, slot, turn))
    })
    .await;
    let Ok(Some((conn, mut ctl, search, client, slot, turn))) = opened else { return };
    search.finish(Some(from));
    let link = Link::new(conn.clone(), &search.secret, true, host.ends(&client));
    if !slot.install(link.clone(), turn) {
        // L'accès vient d'être retiré.
        link.end(Ended::Asked);
        port.forbid(from);
        return;
    }
    log::info!("connexion directe : {client} arrive en {}", super::family(&from));
    if write_msg(&mut ctl, &Msg::DirectReady {}).await.is_ok() {
        let streams = {
            let (host, client, conn) = (host.clone(), client.clone(), Conn::Quic(conn.clone()));
            tokio::spawn(async move {
                while let Some(mut s) = conn.accept().await {
                    match timeout(HANDSHAKE, read_msg(&mut s)).await {
                        // Admin seulement : Kyber en TCP et les consoles restent par le relais.
                        Ok(Ok(Some(Msg::Open { service: crate::msg::Service::AdminTls, .. }))) => host.admin(&client, s),
                        _ => s.reset(),
                    }
                }
            })
        };
        let (mut loaded, mut again) = (0, LOAD_AGAIN);
        while let Ok(Some(msg)) = read_msg(&mut ctl).await {
            match msg {
                // Les paliers dans l'ordre, deux refaits au plus, avant que l'image ne passe.
                Msg::DirectLoad { step, kbps } if (step == loaded + 1 || step == loaded && again > 0) && (1..=LOAD_STEPS).contains(&step) && !link.in_use() => {
                    if step == loaded {
                        again -= 1;
                    }
                    loaded = step;
                    let sent = link.load(step, kbps).await;
                    if step == LOAD_STEPS {
                        link.expect();
                    }
                    if write_msg(&mut ctl, &Msg::DirectLoaded { step, sent }).await.is_err() {
                        break;
                    }
                }
                Msg::DirectUse { hold_ms } if loaded == LOAD_STEPS => link.engage(Duration::from_millis(hold_ms.into())),
                _ => {}
            }
        }
        conn.closed().await;
        streams.abort();
    }
    link.end(Ended::Asked);
    port.forbid(from);
    let mut mine = slot.link.lock().unwrap();
    if mine.as_ref().is_some_and(|l| Arc::ptr_eq(l, &link)) {
        *mine = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Nowhere;
    impl Ends for Nowhere {
        fn relay(&self, _: u32, _: &[u8]) {}
        fn deliver(&self, _: u32, _: bytes::Bytes) -> bool {
            true
        }
    }

    #[test]
    fn au_rythme_de_la_station() {
        let b = Budget::default();
        let soon = Duration::from_secs(30);
        assert!(b.take("a", "ana", soon));
        assert!(!b.take("b", "leo", soon), "trop tôt, pour tous");
        let many = |device: &dyn Fn(usize) -> String, account: &dyn Fn(usize) -> String| (0..1000).filter(|n| b.take(&device(*n), &account(*n), Duration::ZERO)).count();
        assert_eq!(many(&|_| "a".into(), &|_| "ana".into()), PER_DEVICE - 1);
        assert_eq!(many(&|n| format!("neuve {n}"), &|_| "ana".into()), PER_ACCOUNT - PER_DEVICE, "une clé neuve à chaque fois");
        assert!(b.take("b", "leo", Duration::ZERO), "la part d'un autre reste entière");
        assert_eq!(many(&|n| n.to_string(), &|n| n.to_string()), SEARCHES_PER_HOUR - PER_ACCOUNT - 1);
    }

    #[test]
    fn une_app_ne_demande_que_chez_elle() {
        let list = |s: &[&str]| s.iter().map(|a| a.parse().unwrap()).collect::<Vec<SocketAddr>>();
        let asked = list(&["82.64.1.2:40000", "5.6.7.8:40000", "[2a01:e0a:1::2]:40000", "[2a01:e0a:9::2]:40000"]);
        assert_eq!(may_ask("82.64.1.2".parse().unwrap(), &asked), list(&["82.64.1.2:40000", "[2a01:e0a:1::2]:40000"]));
        assert_eq!(may_ask("2a01:e0a:9::7".parse().unwrap(), &asked), list(&["[2a01:e0a:9::2]:40000"]));
        assert!(may_ask("9.9.9.9".parse().unwrap(), &asked[..2]).is_empty());
    }

    /// Une place fermée entre la preuve de l'app et l'installation du canal
    /// n'en garde aucun.
    #[tokio::test]
    async fn retrait_pendant_l_installation() {
        let identity = StationIdentity::generate().unwrap();
        let server = quinn::Endpoint::server(server_config(&identity).unwrap(), "127.0.0.1:0".parse().unwrap()).unwrap();
        let client = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap()).unwrap();
        let to = server.local_addr().unwrap();
        let accept = tokio::spawn(async move { server.accept().await.unwrap().await.unwrap() });
        let tls = rustls::ClientConfig::builder_with_provider(crate::tls::provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates({
                let mut roots = rustls::RootCertStore::empty();
                roots.add(identity.client_auth().certs[0].clone()).unwrap();
                roots
            })
            .with_no_client_auth();
        let mut tls = tls;
        tls.alpn_protocols = vec![ALPN_DIRECT.to_vec()];
        let cfg = quic::client_config(tls, Kind::Direct, quic::CLIENT_KEEP_ALIVE).unwrap();
        let _conn = client.connect_with(cfg, to, "kybernow-station").unwrap().await.unwrap();
        let conn = accept.await.unwrap();
        let slot = Slot::default();
        let turn = slot.turn();
        slot.close();
        let link = Link::new(conn, &[0; 32], true, Arc::new(Nowhere));
        assert!(!slot.install(link.clone(), turn), "fermée entre-temps");
        assert!(slot.link().is_none());
        assert!(slot.install(link, slot.turn()), "un nouvel accord, un nouveau canal");
        slot.close();
        assert!(slot.link().is_none());
    }
}
