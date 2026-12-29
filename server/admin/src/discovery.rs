//! Annonce de la console sur le réseau local (Bonjour / mDNS), pour que les
//! apps KyberNow trouvent l'ordinateur toutes seules.
//!
//! Service `_kybernow._tcp`, au port de la console, avec dans ses données :
//! `v` (version du format), `name` (nom de l'ordinateur), `fp` (empreinte
//! SHA-256 du certificat de la console, que l'app vérifie à la connexion) et
//! `kyber` (`1` : un serveur Kyber est installé derrière la console ; `0` :
//! console seule, une session n'y démarrerait pas, les apps ne la proposent
//! pas). Une annonce sans `kyber` vient d'une console d'une version précédente :
//! les apps la proposent.
//!
//! Nom d'instance (docs/comptes.md, « Annonce de la Station », 08/12/2026) :
//! le nom de l'ordinateur suivi des quatre premiers signes de l'empreinte
//! (« PC-DE-MATTHIEU · 3f9a »), sans sondage de conflit. Avec le sondage,
//! mdns-sd renommait seulement la partie en conflit (PTR et TXT en
//! « PC-DE-MATTHIEU (2) », SRV resté sous l'ancien nom) : l'annonce ne se
//! résolvait plus et les apps croyaient l'ordinateur hors de chez lui. Si un
//! renommage arrive quand même, l'annonce est retirée et republiée entière.

use mdns_sd::{ServiceDaemon, ServiceInfo};

use crate::service::{ServiceControl, ServiceState};

pub const SERVICE_TYPE: &str = "_kybernow._tcp.local.";

/// Un serveur Kyber utilisable derrière la console : sa configuration est là
/// et son service Windows existe (le service simulé du Mac de développement
/// ne compte pas). `forced` : `--announce-kyber`, pour le développement.
pub fn kyber_ready(forced: bool, config_found: bool, service: &dyn ServiceControl) -> bool {
    forced || (config_found && !service.is_simulated() && !matches!(service.state(), Ok(ServiceState::NotInstalled)))
}

/// La variable qui vaut `--no-announce`, pour un lanceur d'essais.
pub const QUIET_ENV: &str = "KYBERNOW_NO_ANNOUNCE";

/// Cet Admin peut-il s'annoncer ? Un Admin d'essai prendrait sinon la place
/// d'un ordinateur de la maison dans les apps. `refused` : `--no-announce` ;
/// `asked` : `--announce-kyber`, pour essayer l'ajout depuis les apps.
pub fn may_announce(refused: bool, asked: bool) -> bool {
    let quiet = refused || std::env::var_os(QUIET_ENV).is_some_and(|v| !v.is_empty() && v != "0");
    #[cfg(target_os = "macos")]
    let station = crate::mac::is_station() || std::env::current_exe().is_ok_and(|exe| crate::mac::in_app(&exe));
    #[cfg(not(target_os = "macos"))]
    let station = true;
    allowed(quiet, asked, station)
}

/// `station` : l'Admin d'une app installée, ou d'une Station que l'on désigne
/// (`KYBERNOW_KYBER_PLIST`). Toujours vrai hors du Mac, où l'on n'a pas ce repère.
fn allowed(quiet: bool, asked: bool, station: bool) -> bool {
    !quiet && (asked || station)
}

/// Démarre l'annonce ; elle dure tant que le démon renvoyé est gardé.
/// Le nom d'instance : le nom de l'ordinateur et les quatre premiers signes
/// de l'empreinte (`sha256:64:30:81:…` → « 6430 »), pour qu'aucun autre
/// ordinateur du réseau ne le partage. Les apps affichent `name`, pas lui.
pub fn instance_name(name: &str, fingerprint: Option<&str>) -> String {
    let short: String = fingerprint
        .map(|fp| fp.trim_start_matches("sha256:").chars().filter(char::is_ascii_hexdigit).take(4).collect::<String>().to_lowercase())
        .unwrap_or_default();
    if short.len() == 4 { format!("{name} · {short}") } else { name.to_string() }
}

pub fn announce(port: u16, fingerprint: Option<&str>, kyber: bool) -> Option<ServiceDaemon> {
    let daemon = match ServiceDaemon::new() {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!("annonce Bonjour impossible : {e}");
            return None;
        }
    };
    let name = crate::system::computer_name().unwrap_or_else(|| "KyberNow".into());
    // Nom réseau pour l'adresse (sans espaces) ; le nom affiché peut en avoir.
    let host_name = hostname::get().map(|h| h.to_string_lossy().into_owned()).unwrap_or_else(|_| "kybernow".into());
    let host = format!("{}.local.", host_name.trim_end_matches(".local").to_lowercase());
    let instance = instance_name(&name, fingerprint);
    let mut properties = vec![("v", "1".to_string()), ("name", name.clone()), ("kyber", if kyber { "1" } else { "0" }.to_string())];
    if let Some(fp) = fingerprint {
        properties.push(("fp", fp.to_string()));
    }
    // Station Mac : une seule adresse, celle par laquelle le Mac répond (la
    // route principale : l'Ethernet avant le Wi-Fi). Un Mac branché deux fois
    // au même réseau répond depuis cette adresse-là ; une app qui en visait une
    // autre ne recevait pas l'image de Kyber (UDP, docs/station-macos.md).
    #[cfg(not(windows))]
    let single = crate::mac::is_station();
    #[cfg(windows)]
    let single = false;
    // Sans sondage : le nom d'instance est propre à cet ordinateur (voir plus haut).
    let make = {
        let (instance, host, properties) = (instance.clone(), host.clone(), properties.clone());
        move |ip: Option<&str>| -> Option<ServiceInfo> {
            match ServiceInfo::new(SERVICE_TYPE, &instance, &host, ip.unwrap_or(""), port, &properties[..]) {
                Ok(mut i) => {
                    i.set_requires_probe(false);
                    Some(if ip.is_some() { i } else { i.enable_addr_auto() })
                }
                Err(e) => {
                    tracing::warn!("annonce Bonjour impossible : {e}");
                    None
                }
            }
        }
    };
    let address = if single { crate::tls::lan_ip() } else { None };
    let current = std::sync::Arc::new(std::sync::Mutex::new(address.clone()));
    let info = make(address.as_deref())?;
    let fullname = info.get_fullname().to_string();
    match daemon.register(info) {
        Ok(()) => {
            tracing::info!(
                "annoncé sur le réseau local (Bonjour) : {instance}, port {port}, kyber={}{}",
                u8::from(kyber),
                address.as_deref().map(|a| format!(", adresse {a}")).unwrap_or_default()
            );
        }
        Err(e) => {
            tracing::warn!("annonce Bonjour impossible : {e}");
            return None;
        }
    }
    // Garde-fou : un renommage malgré tout (conflit) → retirer l'annonce et la republier entière.
    match daemon.monitor() {
        Ok(events) => {
            let (daemon, make, current) = (daemon.clone(), make.clone(), current.clone());
            std::thread::spawn(move || {
                while let Ok(event) = events.recv() {
                    if let mdns_sd::DaemonEvent::NameChange(change) = event {
                        tracing::warn!("annonce Bonjour renommée ({} → {}) : republiée entière", change.original, change.new_name);
                        let _ = daemon.unregister(&fullname);
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        let ip = current.lock().unwrap_or_else(|e| e.into_inner()).clone();
                        if let Some(info) = make(ip.as_deref())
                            && let Err(e) = daemon.register(info)
                        {
                            tracing::warn!("annonce Bonjour : republication impossible : {e}");
                        }
                    }
                }
            });
        }
        Err(e) => tracing::warn!("annonce Bonjour : suivi des renommages impossible : {e}"),
    }
    if single {
        // L'adresse suit la route principale (Ethernet débranché : le Wi-Fi).
        let daemon = daemon.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(15));
                let now = crate::tls::lan_ip();
                let mut held = current.lock().unwrap_or_else(|e| e.into_inner());
                if now != *held {
                    if now.is_some()
                        && let Some(info) = make(now.as_deref())
                        && daemon.register(info).is_ok()
                    {
                        tracing::info!("annonce Bonjour : nouvelle adresse {}", now.as_deref().unwrap_or("?"));
                    }
                    *held = now;
                }
            }
        });
    }
    Some(daemon)
}

// Le service simulé n'existe pas sous Windows.
#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn nom_d_instance() {
        assert_eq!(instance_name("PC-DE-MATTHIEU", Some("sha256:64:30:81:d5:70")), "PC-DE-MATTHIEU · 6430");
        assert_eq!(instance_name("PC-DE-MATTHIEU", Some("sha256:AB:CD:EF:01")), "PC-DE-MATTHIEU · abcd");
        assert_eq!(instance_name("PC-DE-MATTHIEU", None), "PC-DE-MATTHIEU");
        assert_eq!(instance_name("PC", Some("sha256:6")), "PC");
    }

    /// Un Admin d'essai reste muet sur le réseau de la maison.
    #[test]
    fn un_admin_d_essai_ne_s_annonce_pas() {
        assert!(allowed(false, false, true), "une vraie Station s'annonce");
        assert!(!allowed(false, false, false), "compilé pour travailler, sur Mac");
        assert!(allowed(false, true, false), "--announce-kyber le demande");
        assert!(!allowed(true, false, true) && !allowed(true, true, true), "--no-announce passe avant tout");
        // Ces essais tournent depuis un dossier de compilation.
        #[cfg(target_os = "macos")]
        if std::env::var_os(crate::mac::PLIST_ENV).is_none() {
            assert!(!may_announce(false, false));
        }
    }

    #[test]
    fn console_sans_kyber() {
        let simulated = crate::service::Simulated::default();
        assert!(!kyber_ready(false, true, &simulated), "le service simulé n'est pas un serveur Kyber");
        assert!(kyber_ready(true, false, &simulated), "--announce-kyber force l'annonce");
    }
}
