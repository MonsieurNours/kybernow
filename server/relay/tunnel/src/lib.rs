//! Tunnel du relais de KyberNow (docs/relais.md) : ce que le relais, Admin et
//! le cœur des apps partagent.
//!
//! - [`msg`] et [`frame`] : les messages (JSON, versionnés) et leurs trames,
//!   les datagrammes `[flux][paquet]` ;
//! - [`id`] : identifiant de la Station (clé publique), du client (jeton),
//!   empreintes ;
//! - [`addr`] : l'adresse d'un relais, `hôte:port#sha256:…` ;
//! - [`tls`], [`quic`], [`transport`] : QUIC (`kn-ctl/1`, `kn-media/1`) et
//!   TLS sur TCP avec yamux (`kn-tcp/1`) sous une même forme, règle de
//!   taille, contrôle de congestion permissif ;
//! - [`client`] (fonction `client`) : le tunnel d'une app et ses points
//!   d'écoute sur la boucle locale ;
//! - [`station`] et [`identity`] (fonction `station`) : l'agent de la Station ;
//! - [`lookup`] : la réponse de `GET /v1/codes/{code}` et la signature de
//!   l'empreinte d'Admin ;
//! - [`console`] : les ports d'une console PlayStation qui passent par le tunnel ;
//! - [`pairing`] : le code d'ajout d'un appareil, calculé des deux côtés ;
//! - [`wake`] : le réveil d'un ordinateur par une autre Station ;
//! - [`direct`] : la connexion directe hors de chez soi (docs/connexion-directe.md) ;
//! - [`webauthn`] : les passkeys (comptes du relais, clé d'Admin à distance de la Station) ;
//! - [`access`] : le jeton d'accès des comptes KyberNow (docs/comptes.md),
//!   signé par le relais, vérifié par la Station, et la clé de `GET /v1/keys`.

pub mod access;
pub mod addr;
pub mod congestion;
pub mod console;
#[cfg_attr(not(all(feature = "client", feature = "station")), allow(dead_code))]
pub mod device;
mod dial;
pub mod direct;
pub mod error;
pub mod frame;
pub mod id;
pub mod lookup;
pub mod msg;
pub mod pairing;
pub mod quic;
pub mod screen;
pub mod tls;
pub mod transport;
pub mod wake;
pub mod webauthn;

#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "station")]
pub mod identity;
#[cfg(feature = "station")]
pub mod station;
#[cfg(feature = "test-relay")]
pub mod testing;

pub use addr::{DEFAULT_PORT, DEFAULT_RELAY, RelayAddr};
pub use dial::{DialError, QUIC_DIAL_TIMEOUT, QUIC_RETRY_EVERY, backoff};
pub use error::TunnelError;
pub use msg::{ConsoleTarget, Msg, Service, StreamHeader, StreamKind, To};
pub use transport::{RelayStream, Transport};

#[cfg(feature = "client")]
pub use client::{ClientConfig, Flow, LocalListener, Tunnel, TunnelStats};
#[cfg(feature = "station")]
pub use identity::StationIdentity;
#[cfg(feature = "station")]
pub use station::{AdminInfo, Agent, AgentConfig, AgentState, AttachCode, FlowRequest, Incoming};

/// Version du protocole du tunnel (`hello.v`, `welcome.v`).
pub const PROTOCOL_VERSION: u32 = 1;
