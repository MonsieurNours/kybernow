//! Le direct, côté app : chercher la Station avec son offre, ouvrir le canal,
//! mesurer les deux chemins, et ne basculer que si le direct est meilleur.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use tokio::sync::watch;
use tokio::time::timeout;

use super::link::{Ended, Ends, LOAD_AGAIN, LOAD_STEPS, Link, Load, Measure, Way};
use super::nets::Guard;
use super::probe::{Search, Searches, proof, unhex};
use super::{ALPN_DIRECT, DirectError, Offer, Port, SEARCH, VERSION};
use crate::frame::{read_msg, write_msg};
use crate::msg::Msg;
use crate::quic::{self, Kind};
use crate::transport::{AbortOnDrop, RelayStream};

/// Après une première réponse, le temps d'en voir une meilleure.
const SETTLE: Duration = Duration::from_millis(150);
const HANDSHAKE: Duration = Duration::from_secs(3);

/// Au journal, sans adresse.
fn say(what: &str) {
    log::info!("connexion directe : {what}");
    #[cfg(feature = "test-net")]
    println!("{what}");
}

/// La Station, reconnue à l'identifiant que l'app a gardé.
#[derive(Debug)]
struct StationVerifier {
    station: String,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for StationVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if crate::id::station_id_of_cert(end_entity).as_deref() == Some(self.station.as_str()) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(rustls::CertificateError::ApplicationVerificationFailure))
        }
    }

    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

fn client_config(station: &str) -> Result<quinn::ClientConfig, String> {
    let provider = crate::tls::provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(StationVerifier { station: station.into(), provider }))
        .with_no_client_auth();
    tls.alpn_protocols = vec![ALPN_DIRECT.to_vec()];
    // Pas de reprise : la preuve ne vaut que pour cette connexion.
    tls.resumption = rustls::client::Resumption::disabled();
    quic::client_config(tls, Kind::Direct, quic::CLIENT_KEEP_ALIVE)
}

/// Le canal ouvert vers la Station, côté app.
pub(crate) struct AppSide {
    pub link: Arc<Link>,
    ctl: tokio::sync::Mutex<RelayStream>,
    port: Port,
    addr: SocketAddr,
}

impl Drop for AppSide {
    fn drop(&mut self) {
        self.link.end(Ended::Asked);
        self.port.forbid(self.addr);
    }
}

impl AppSide {
    /// Cherche la Station et ouvre le canal ; rien ne change encore de chemin.
    pub async fn open(searches: &Searches, ports: Vec<Port>, guard: Guard, station: &str, offer: &Offer, ends: Arc<dyn Ends>) -> Result<AppSide, DirectError> {
        let (Some(id), Some(secret)) = (unhex::<8>(&offer.id), unhex::<32>(&offer.secret)) else { return Err(DirectError::Refused) };
        if offer.v != VERSION {
            return Err(DirectError::Refused);
        }
        let search = Search::new(false, id, secret, ports, guard, &offer.addresses);
        if !search.has_targets() {
            return Err(DirectError::NoAddress);
        }
        searches.add(search.clone());
        let r = Self::search(&search, station, ends).await;
        searches.remove(&id);
        search.finish(r.as_ref().ok().map(|s| s.addr));
        r
    }

    async fn search(search: &Arc<Search>, station: &str, ends: Arc<dyn Ends>) -> Result<AppSide, DirectError> {
        let _probing = AbortOnDrop(tokio::spawn(search.clone().run(SEARCH)));
        let first = search.proved.notified();
        if timeout(SEARCH, first).await.is_err() && search.best().is_none() {
            return Err(DirectError::NoPath);
        }
        tokio::time::sleep(SETTLE).await;
        let (port, addr) = search.best().ok_or(DirectError::NoPath)?;
        let cfg = client_config(station).map_err(|_| DirectError::Closed)?;
        let connecting = port.endpoint.connect_with(cfg, addr, "kybernow-station").map_err(|_| DirectError::Closed)?;
        let conn = match timeout(HANDSHAKE, connecting).await {
            Ok(Ok(c)) => c,
            _ => return Err(DirectError::NoPath),
        };
        let hello = async {
            let (send, recv) = conn.open_bi().await.ok()?;
            let mut ctl = RelayStream::quic(send, recv);
            let proof = STANDARD.encode(proof(&conn, &search.secret, &search.id)?);
            write_msg(&mut ctl, &Msg::DirectHello { id: crate::id::hex(&search.id), proof }).await.ok()?;
            matches!(read_msg(&mut ctl).await, Ok(Some(Msg::DirectReady {}))).then_some(ctl)
        };
        match timeout(HANDSHAKE, hello).await.ok().flatten() {
            Some(ctl) => {
                log::info!("connexion directe : un chemin en {} s'ouvre", super::family(&addr));
                Ok(AppSide { link: Link::new(conn, &search.secret, false, ends), ctl: tokio::sync::Mutex::new(ctl), port, addr })
            }
            None => {
                conn.close(0u32.into(), b"");
                Err(DirectError::Refused)
            }
        }
    }

    /// Prouve que le direct vaut mieux que le relais, sans que l'image y passe
    /// encore : sa taille de paquet, son aller-retour, puis une courte charge
    /// (`kbps` : le débit de l'image). Au moindre doute, non.
    pub async fn prove(&self, kbps: u32) -> Result<Measure, DirectError> {
        let doubt = || if matches!(self.link.way(), Way::Ended(_)) { DirectError::NoPath } else { DirectError::NotBetter };
        if !self.link.ready().await {
            say("les paquets de l'image ne tiennent pas");
            return Err(doubt());
        }
        let m = self.link.measure().await;
        if !m.better() {
            say(&format!("pas mieux que le relais ({m:?})"));
            return Err(doubt());
        }
        let mut again = LOAD_AGAIN;
        for step in 1..=LOAD_STEPS {
            // Rien de perdu, mais un aller-retour plus long : un à-coup de l'appareil
            // ou du Wi-Fi passe, une ligne pleine non. Le palier se refait une fois.
            let mut passed = self.load(step, kbps, &m).await.unwrap_or(Load::Lost);
            if passed == Load::Slower && again > 0 {
                again -= 1;
                passed = self.load(step, kbps, &m).await.unwrap_or(Load::Lost);
            }
            if passed != Load::Passed {
                say(&format!("la charge ne passe pas (palier {step}, {:?})", self.link.round_trips()));
                return Err(doubt());
            }
        }
        Ok(m)
    }

    async fn load(&self, step: u8, kbps: u32, m: &Measure) -> std::io::Result<Load> {
        self.link.load_begins(step);
        let mut ctl = self.ctl.lock().await;
        write_msg(&mut *ctl, &Msg::DirectLoad { step, kbps }).await?;
        let echoes = async {
            loop {
                self.link.load_echo();
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        };
        let sent = tokio::select! {
            r = timeout(HANDSHAKE, read_msg(&mut *ctl)) => match r {
                Ok(Ok(Some(Msg::DirectLoaded { step: s, sent }))) if s == step => sent,
                _ => return Ok(Load::Lost),
            },
            () = echoes => return Ok(Load::Lost),
        };
        let passed = self.link.load_passed(sent, m).await;
        if passed != Load::Passed {
            say(&format!("palier {step} : {passed:?}, {} paquets sur {sent}", self.link.loaded()));
        }
        Ok(passed)
    }

    /// L'image passe sur le direct, d'abord à l'essai.
    pub async fn engage(&self, m: &Measure) -> Result<(), DirectError> {
        let hold = m.hold();
        self.link.watch(m);
        self.link.holds(hold);
        write_msg(&mut *self.ctl.lock().await, &Msg::DirectUse { hold_ms: hold.as_millis() as u32 }).await.map_err(|_| DirectError::NoPath)?;
        self.link.engage(hold);
        Ok(())
    }

    /// Revient au relais, puis ferme.
    pub async fn leave(&self, why: Ended) {
        self.link.quit(why);
        let _ = timeout(HANDSHAKE, self.link.subscribe().wait_for(|w| matches!(w, Way::Ended(_)))).await;
    }

    pub fn subscribe(&self) -> watch::Receiver<Way> {
        self.link.subscribe()
    }
}
