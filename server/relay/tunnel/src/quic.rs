//! Réglages QUIC du tunnel (docs/relais.md, « Connexions ») : MTU de départ
//! 1280, recherche jusqu'à 1472, coupure après 30 s ; `kn-ctl/1` en Cubic,
//! `kn-media/1` en contrôle permissif avec une file de datagrammes bornée.

use std::sync::Arc;
use std::time::Duration;

use quinn::{IdleTimeout, MtuDiscoveryConfig, TransportConfig, VarInt};

use crate::congestion::PermissiveFactory;

pub const ALPN_CTL: &[u8] = b"kn-ctl/1";
pub const ALPN_MEDIA: &[u8] = b"kn-media/1";
pub const ALPN_TCP: &[u8] = b"kn-tcp/1";

/// MTU de départ (charge UDP), de quoi passer un paquet de 1200 octets.
pub const INITIAL_MTU: u16 = 1280;
/// En direct, la charge UDP ne se cherche pas : un paquet de l'image
/// ([`crate::direct::PACKET_CAP`]) et ce qui l'entoure, ou ce chemin ne sert à rien.
/// La recherche de quinn prend des paquets qui se doublent, ou quelques pertes vues
/// d'un coup, pour un chemin où les gros ne passent plus, et refuse alors tous ceux
/// de l'image. S'ils cessent vraiment de passer, [`crate::direct::link`] le voit.
pub const DIRECT_MTU: u16 = 1408;
/// Plafond de la recherche de MTU.
pub const MTU_UPPER_BOUND: u16 = 1472;
/// Coupure sans nouvelles.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Signe de vie de la Station.
pub const STATION_KEEP_ALIVE: Duration = Duration::from_secs(10);
/// Signe de vie d'une app.
pub const CLIENT_KEEP_ALIVE: Duration = Duration::from_secs(5);
/// File d'envoi des datagrammes : au-delà, les plus anciens sont jetés.
pub const DATAGRAM_SEND_BUFFER: usize = 1024 * 1024;
/// File de réception des datagrammes.
pub const DATAGRAM_RECEIVE_BUFFER: usize = 4 * 1024 * 1024;

/// Place demandée pour ce qu'un socket UDP du tunnel reçoit.
const RECEIVE_BUFFER: usize = 4 * 1024 * 1024;

/// Fait de la place aux grosses images : à 60 Mbit/s, une image arrive d'un coup,
/// et le système en jetait des paquets quand le programme tardait un peu. Chaque
/// système a son plafond ; on prend ce qu'il donne, jamais moins qu'avant.
/// L'envoi garde la place du système : plus grande, l'image y prendrait du retard
/// sur une ligne trop étroite, au lieu de le dire.
pub(crate) fn roomy(socket: std::net::UdpSocket) -> std::net::UdpSocket {
    let s = socket2::SockRef::from(&socket);
    let had = s.recv_buffer_size().unwrap_or(0);
    let _ = std::iter::successors(Some(RECEIVE_BUFFER), |n| Some(n / 2)).take(5).take_while(|n| *n > had).find(|n| s.set_recv_buffer_size(*n).is_ok());
    // Un plafond ne se dit pas : seule la taille relue compte.
    log::info!("socket du tunnel : {} Kio en réception", s.recv_buffer_size().unwrap_or(0) / 1024);
    socket
}

/// Les deux connexions QUIC d'un bout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ctl,
    Media,
    /// `kn-direct/1` : les paquets comme `Media`, et des flux vers Admin.
    Direct,
}

fn base(keep_alive: Duration) -> TransportConfig {
    let mut t = TransportConfig::default();
    t.max_idle_timeout(Some(IdleTimeout::try_from(IDLE_TIMEOUT).expect("30 s tient dans un VarInt")));
    t.keep_alive_interval(Some(keep_alive));
    t.initial_mtu(INITIAL_MTU);
    let mut mtu = MtuDiscoveryConfig::default();
    mtu.upper_bound(MTU_UPPER_BOUND);
    t.mtu_discovery_config(Some(mtu));
    t
}

/// Réglages d'une connexion du côté qui se connecte (Station, app).
pub fn transport(kind: Kind, keep_alive: Duration) -> TransportConfig {
    let mut t = base(keep_alive);
    match kind {
        Kind::Ctl => {
            t.max_concurrent_bidi_streams(VarInt::from_u32(256));
            t.max_concurrent_uni_streams(VarInt::from_u32(0));
            t.datagram_receive_buffer_size(None);
            // Une image en WebSocket (navigateur, repli de kyclient) passe par
            // ces flux : de quoi tenir ~200 Mbit/s à 40 ms d'aller-retour.
            t.stream_receive_window(VarInt::from_u32(4 * 1024 * 1024));
            t.receive_window(VarInt::from_u32(16 * 1024 * 1024));
            t.send_window(16 * 1024 * 1024);
        }
        Kind::Direct => {
            // Le silence se voit en 100 ms ([`crate::direct::link`]) ; ceci ne
            // sert qu'à un canal ouvert et pas encore utilisé.
            t.max_idle_timeout(Some(IdleTimeout::try_from(Duration::from_secs(12)).expect("12 s tient dans un VarInt")));
            t.congestion_controller_factory(Arc::new(PermissiveFactory));
            t.initial_mtu(DIRECT_MTU);
            t.min_mtu(DIRECT_MTU);
            t.mtu_discovery_config(None);
            t.max_concurrent_bidi_streams(VarInt::from_u32(16));
            t.max_concurrent_uni_streams(VarInt::from_u32(256));
            t.datagram_receive_buffer_size(Some(DATAGRAM_RECEIVE_BUFFER));
            t.datagram_send_buffer_size(DATAGRAM_SEND_BUFFER);
        }
        Kind::Media => {
            t.congestion_controller_factory(Arc::new(PermissiveFactory));
            t.max_concurrent_bidi_streams(VarInt::from_u32(0));
            // Les paquets de secours (règle de taille) : un flux par paquet.
            t.max_concurrent_uni_streams(VarInt::from_u32(256));
            t.datagram_receive_buffer_size(Some(DATAGRAM_RECEIVE_BUFFER));
            t.datagram_send_buffer_size(DATAGRAM_SEND_BUFFER);
        }
    }
    t
}

/// Configuration client quinn d'après une configuration rustls (TLS 1.3).
pub fn client_config(tls: rustls::ClientConfig, kind: Kind, keep_alive: Duration) -> Result<quinn::ClientConfig, String> {
    let crypto = quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|e| e.to_string())?;
    let mut cfg = quinn::ClientConfig::new(Arc::new(crypto));
    cfg.transport_config(Arc::new(transport(kind, keep_alive)));
    Ok(cfg)
}

#[cfg(feature = "server")]
pub use server::{alpn, incoming_config, peer_station_id, server_transport};

#[cfg(feature = "server")]
mod server {
    use super::*;
    use crate::congestion::{CcMode, SwitchableFactory};

    /// Réglages des connexions entrantes du relais : l'ALPN n'est connu
    /// qu'après la négociation, donc tout est permis (flux et datagrammes),
    /// et le contrôle de congestion bascule en permissif par `mode`.
    pub fn server_transport(mode: CcMode) -> TransportConfig {
        // Le relais ne fait pas de signe de vie lui-même : chaque bout en fait.
        let mut t = base(Duration::from_secs(15));
        t.congestion_controller_factory(Arc::new(SwitchableFactory { mode }));
        t.max_concurrent_bidi_streams(VarInt::from_u32(256));
        t.max_concurrent_uni_streams(VarInt::from_u32(256));
        t.datagram_receive_buffer_size(Some(DATAGRAM_RECEIVE_BUFFER));
        t.datagram_send_buffer_size(DATAGRAM_SEND_BUFFER);
        t.stream_receive_window(VarInt::from_u32(4 * 1024 * 1024));
        t.receive_window(VarInt::from_u32(16 * 1024 * 1024));
        t.send_window(16 * 1024 * 1024);
        t
    }

    /// L'ALPN négocié d'une connexion.
    pub fn alpn(conn: &quinn::Connection) -> Option<Vec<u8>> {
        conn.handshake_data()?.downcast::<quinn::crypto::rustls::HandshakeData>().ok()?.protocol
    }

    /// L'identifiant de Station du certificat client, s'il y en a un.
    pub fn peer_station_id(conn: &quinn::Connection) -> Option<String> {
        let certs = conn.peer_identity()?.downcast::<Vec<rustls::pki_types::CertificateDer<'static>>>().ok()?;
        crate::id::station_id_of_cert(certs.first()?)
    }

    /// La configuration d'une connexion entrante, avec son propre [`CcMode`].
    pub fn incoming_config(base: &quinn::ServerConfig) -> (quinn::ServerConfig, CcMode) {
        let mode = CcMode::new();
        let mut cfg = base.clone();
        cfg.transport = Arc::new(server_transport(mode.clone()));
        (cfg, mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_socket_a_de_la_place() {
        let plain = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let s = socket2::SockRef::from(&plain);
        let (r, w) = (s.recv_buffer_size().unwrap(), s.send_buffer_size().unwrap());
        let wide = roomy(std::net::UdpSocket::bind("127.0.0.1:0").unwrap());
        let s = socket2::SockRef::from(&wide);
        assert!(s.recv_buffer_size().unwrap() > r);
        assert_eq!(s.send_buffer_size().unwrap(), w, "l'envoi comme avant");
    }
}
