//! Le direct, côté Station : une offre à la demande d'Admin, la porte ouverte
//! aux seules adresses prouvées, la preuve de l'app, puis les mêmes flux que
//! par le relais.
//!
//! Admin seul décide ([`crate::station::Agent::direct_offer`]) ; retirer une
//! autorisation ferme le canal ([`crate::station::Agent::direct_close`]).

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rustls::pki_types::PrivateKeyDer;
use tokio::time::timeout;

use super::link::{Ended, Ends, Link};
use super::probe::{Search, Searches, check_proof, unhex};
use super::{ALPN_DIRECT, Port};
use crate::frame::{read_msg, write_msg};
use crate::identity::StationIdentity;
use crate::msg::Msg;
use crate::quic::{self, Kind};
use crate::transport::{Conn, RelayStream};

const HANDSHAKE: Duration = Duration::from_secs(5);
/// Entre deux offres au même appareil.
pub(crate) const OFFER_EVERY: Duration = Duration::from_secs(2);

/// La place du canal d'un client : ses flux la gardent, le canal y vient et en part.
#[derive(Default)]
pub(crate) struct Slot {
    link: Mutex<Option<Arc<Link>>>,
    pub last_offer: Mutex<Option<Instant>>,
    pub search: Mutex<Option<Arc<Search>>>,
}

impl Slot {
    pub fn link(&self) -> Option<Arc<Link>> {
        self.link.lock().unwrap().clone()
    }

    fn set(&self, link: Option<Arc<Link>>) {
        let old = std::mem::replace(&mut *self.link.lock().unwrap(), link);
        if let Some(old) = old {
            old.end(Ended::Asked);
        }
    }

    pub fn close(&self) {
        self.set(None);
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
    /// Prend la recherche (elle ne sert qu'une fois), et la place de son client.
    fn claim(&self, search: &Arc<Search>) -> Option<(String, Arc<Slot>)>;
    fn ends(&self, client: &str) -> Arc<dyn Ends>;
    /// Un flux vers Admin, comme par le relais.
    fn admin(&self, client: &str, from: SocketAddr, stream: RelayStream);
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
        let (client, slot) = host.claim(&search)?;
        Some((conn, ctl, search, client, slot))
    })
    .await;
    let Ok(Some((conn, mut ctl, search, client, slot))) = opened else { return };
    search.finish(Some(from));
    let link = Link::new(conn.clone(), host.ends(&client));
    slot.set(Some(link.clone()));
    log::info!("connexion directe : {client} arrive en {}", super::family(&from));
    if write_msg(&mut ctl, &Msg::DirectReady {}).await.is_ok() {
        let streams = {
            let (host, client, conn) = (host.clone(), client.clone(), Conn::Quic(conn.clone()));
            tokio::spawn(async move {
                while let Some(mut s) = conn.accept().await {
                    match timeout(HANDSHAKE, read_msg(&mut s)).await {
                        // Admin seulement : Kyber en TCP et les consoles restent par le relais.
                        Ok(Ok(Some(Msg::Open { service: crate::msg::Service::AdminTls, .. }))) => host.admin(&client, from, s),
                        _ => s.reset(),
                    }
                }
            })
        };
        while let Ok(Some(msg)) = read_msg(&mut ctl).await {
            match msg {
                Msg::DirectUse { direct: true } => link.engage(),
                Msg::DirectUse { direct: false } => link.disengage(),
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
