//! KyberNow Station pour Mac (docs/station-macos.md).
//!
//! Sur un Mac, Admin est soit une vraie Station (Kyber installé en
//! LaunchAgent : `KYBERNOW_KYBER_PLIST`, sinon
//! `~/Library/LaunchAgents/fr.leslignesclaires.kybernow.station.kyber.plist`),
//! soit le Mac de développement, où tout reste simulé (tests, interface).
//! [`is_station`] le dit, une fois pour toutes au démarrage.
//!
//! Sur une vraie Station, Kyber est piloté par launchd ([`Launchd`]) dans la
//! session de la Station : le domaine `gui/<uid>` du compte qui fait tourner
//! Admin ([`launchd_domain`]), jamais celui de la session devant l'écran (un
//! autre compte après un changement rapide d'utilisateur, STMAC-06).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// L'identifiant de KyberNow Station (app Mac, et `--app-id` sous Linux) ;
/// ses services launchd en dérivent (STCOM-08 : une seule écriture de chaque).
macro_rules! station_id {
    () => {
        "fr.leslignesclaires.kybernow.station"
    };
}
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const STATION_ID: &str = station_id!();
/// Service launchd du serveur Kyber (`server/macos/scripts/run-station.sh`).
pub const KYBER_LABEL: &str = concat!(station_id!(), ".kyber");
/// Service launchd d'Admin.
pub const ADMIN_LABEL: &str = concat!(station_id!(), ".admin");
/// Service launchd de l'icône de la barre des menus.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MENUBAR_LABEL: &str = concat!(station_id!(), ".menubar");
/// Service launchd de l'applicateur des mises à jour.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const UPDATE_LABEL: &str = concat!(station_id!(), ".update");
/// Chemin du plist du LaunchAgent de Kyber, s'il n'est pas à sa place habituelle.
pub const PLIST_ENV: &str = "KYBERNOW_KYBER_PLIST";

static STATION: OnceLock<Option<PathBuf>> = OnceLock::new();

/// Plist du LaunchAgent de Kyber, si ce Mac est une Station.
pub fn kyber_plist() -> Option<&'static Path> {
    STATION
        .get_or_init(|| {
            if !cfg!(target_os = "macos") {
                return None;
            }
            // L'installateur Mac le pose dans les LaunchAgents de l'utilisateur
            // et le redit à Admin par `KYBERNOW_KYBER_PLIST`.
            let given = std::env::var_os(PLIST_ENV).filter(|p| !p.is_empty()).map(PathBuf::from);
            // Sans cette variable, seul l'Admin de l'app installée cherche la
            // Station de ce Mac : ni les essais, ni un Admin compilé pour
            // travailler, qui la redémarreraient avec d'autres réglages.
            let ours = std::env::current_exe().is_ok_and(|exe| in_app(&exe));
            let path = given.or_else(|| {
                let file = format!("Library/LaunchAgents/{KYBER_LABEL}.plist");
                let user = crate::system::home().join(&file);
                ours.then(|| if user.is_file() { user } else { Path::new("/").join(file) })
            })?;
            path.is_file().then_some(path)
        })
        .as_deref()
}

/// Cet exécutable est dans une app (`….app/Contents/MacOS/`), pas dans un dossier de compilation.
pub fn in_app(exe: &Path) -> bool {
    exe.parent().is_some_and(|d| d.ends_with("Contents/MacOS")) && exe.ancestors().any(|d| d.extension().is_some_and(|e| e == "app"))
}

/// Le domaine launchd de la Station : `gui/<uid>` du compte qui fait tourner
/// Admin (et l'applicateur des mises à jour, lancé dans la même session).
/// Pas le propriétaire de `/dev/console` : après un changement rapide
/// d'utilisateur, ou à la fenêtre de connexion, ce serait un autre compte (ou
/// root), et `launchctl` agirait sur ses services (STMAC-06). Compilé sur tout
/// Unix (le redémarrage de la Station est commun), servi sur Mac seulement.
#[cfg(unix)]
pub fn launchd_domain() -> String {
    format!("gui/{}", crate::system::uid())
}

/// Le compte devant l'écran (propriétaire de `/dev/console`) : un autre que
/// celui de la Station après un changement rapide d'utilisateur, root à la
/// fenêtre de connexion. `None` s'il ne se lit pas.
#[cfg(target_os = "macos")]
pub fn console_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/dev/console").ok().map(|m| m.uid())
}

/// `launchctl` : une erreur s'il ne se lance pas (jamais compté comme un succès, STMAC-07).
#[cfg(unix)]
pub fn launchctl(args: &[&str]) -> anyhow::Result<std::process::Output> {
    use anyhow::Context;
    std::process::Command::new("/bin/launchctl").args(args).output().with_context(|| format!("launchctl {}", args.first().copied().unwrap_or("")))
}

/// Ce Mac est une Station (Kyber installé), pas un Mac de développement.
pub fn is_station() -> bool {
    kyber_plist().is_some()
}

/// Adresse de ce Mac à donner à l'appareil `peer` pour l'image (`kyber_host`
/// de `prepare`) : celle de la route principale (`tls::lan_ip`, l'Ethernet
/// avant le Wi-Fi), si `peer` est sur son réseau et l'appelle par une autre
/// adresse. Un Mac branché en Ethernet et en Wi-Fi au même réseau garde sinon
/// l'image sur l'adresse que l'appareil a retenue à l'appairage, souvent le
/// Wi-Fi. Hors Station Mac, ou appareil d'un autre réseau (relais, VPN,
/// Internet) : rien, l'adresse d'Admin reste celle de l'image.
pub fn preferred_host(peer: std::net::IpAddr, called: Option<std::net::IpAddr>) -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        if !is_station() {
            return None;
        }
        let lan: std::net::Ipv4Addr = crate::tls::lan_ip()?.parse().ok()?;
        let ifconfig = std::process::Command::new("/sbin/ifconfig").output().ok()?;
        preferred_among(&String::from_utf8_lossy(&ifconfig.stdout), lan, peer, called)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (peer, called);
        None
    }
}

/// `lan` si `peer` est sur son sous-réseau (masque lu dans `ifconfig`) et
/// n'appelle pas déjà cette adresse.
#[cfg(any(target_os = "macos", test))]
fn preferred_among(
    ifconfig: &str,
    lan: std::net::Ipv4Addr,
    peer: std::net::IpAddr,
    called: Option<std::net::IpAddr>,
) -> Option<String> {
    let std::net::IpAddr::V4(peer) = peer.to_canonical() else { return None };
    if called.map(|c| c.to_canonical()) == Some(std::net::IpAddr::V4(lan)) || peer == lan {
        return None;
    }
    let mask = ifconfig.lines().find_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (words.first() == Some(&"inet") && words.get(1) == Some(&lan.to_string().as_str()))
            .then(|| words.iter().position(|w| *w == "netmask").and_then(|i| words.get(i + 1)))
            .flatten()
            .and_then(|m| u32::from_str_radix(m.trim_start_matches("0x"), 16).ok())
    })?;
    (mask != 0 && u32::from(peer) & mask == u32::from(lan) & mask).then(|| lan.to_string())
}

#[cfg(target_os = "macos")]
pub use launchd::{Launchd, supervise};

#[cfg(target_os = "macos")]
mod launchd {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use anyhow::Result;

    use super::{KYBER_LABEL, launchctl};
    use crate::service::{ServiceControl, ServiceState};

    /// Kyber en LaunchAgent, dans la session de la Station (celle d'Admin).
    pub struct Launchd {
        pub plist: PathBuf,
    }

    fn domain() -> Result<String> {
        Ok(super::launchd_domain())
    }

    /// `state = …` de `launchctl print`, lu tel quel.
    pub(super) fn parse_state(print: &str) -> ServiceState {
        let state = print.lines().map(str::trim).find_map(|l| l.strip_prefix("state = ")).unwrap_or("");
        match state {
            "running" => ServiceState::Running,
            "not running" | "exited" => ServiceState::Stopped,
            "spawn scheduled" | "xpcproxy" => ServiceState::Starting,
            _ => ServiceState::Unknown,
        }
    }

    /// `pid = …` de `launchctl print` (absent s'il ne tourne pas).
    pub(super) fn parse_pid(print: &str) -> Option<u32> {
        print.lines().map(str::trim).find_map(|l| l.strip_prefix("pid = "))?.parse().ok()
    }

    /// Kyber est chargé, ne tourne plus, et sa dernière sortie était une erreur
    /// (« last exit code = 1 », « 78: EX_CONFIG »). Arrêté par Admin, il n'est
    /// plus chargé ; jamais lancé, il n'a pas de code (« (never exited) »).
    pub(super) fn failed(print: &str) -> bool {
        let code = print.lines().map(str::trim).find_map(|l| l.strip_prefix("last exit code = "));
        let code = code.and_then(|c| c.split(':').next()?.trim().parse::<i32>().ok());
        parse_state(print) == ServiceState::Stopped && code.is_some_and(|c| c != 0)
    }

    /// Sans « Démarrer avec l'ordinateur », launchd ne relance Kyber qu'après
    /// un plantage (`autostart.rs`) : après une sortie en erreur, c'est Admin.
    /// Démarrage avec l'ordinateur : launchd s'en charge, Admin n'y touche pas.
    pub fn supervise() {
        let look = || -> Result<bool> {
            let out = launchctl(&["print", &format!("{}/{KYBER_LABEL}", domain()?)])?;
            // Relu à chaque arrêt : le réglage change sans redémarrer Admin.
            Ok(out.status.success() && failed(&String::from_utf8_lossy(&out.stdout)) && crate::autostart::platform().state() == Some(false))
        };
        std::thread::spawn(move || {
            let mut relaunch = Relaunch::default();
            loop {
                std::thread::sleep(Duration::from_secs(5));
                if relaunch.due(look().unwrap_or(false), Instant::now()) {
                    tracing::warn!("Kyber s'est arrêté sur une erreur : relancé");
                    // `kickstart` seul : déchargé entre-temps, il reste arrêté.
                    if let Err(e) = domain().and_then(|d| launchctl(&["kickstart", &format!("{d}/{KYBER_LABEL}")])) {
                        tracing::warn!("Kyber pas relancé : {e:#}");
                    }
                }
            }
        });
    }

    /// Quand relancer Kyber : au bout de 5 s (le temps de laisser passer un
    /// redémarrage de la Station), puis deux fois plus tard à chaque échec, dix
    /// minutes au plus. Dix minutes sans arrêt remettent tout à zéro.
    #[derive(Default)]
    pub(super) struct Relaunch {
        tries: u32,
        failed_at: Option<Instant>,
        last: Option<Instant>,
    }

    impl Relaunch {
        const MOST: Duration = Duration::from_secs(600);

        pub(super) fn due(&mut self, failed: bool, now: Instant) -> bool {
            if !failed {
                self.failed_at = None;
                if self.last.is_some_and(|l| now.duration_since(l) >= Self::MOST) {
                    *self = Self::default();
                }
                return false;
            }
            let since = *self.failed_at.get_or_insert(now);
            let wait = Duration::from_secs(5 << self.tries.min(7)).min(Self::MOST);
            if now.duration_since(since) < wait {
                return false;
            }
            (self.tries, self.failed_at, self.last) = (self.tries + 1, None, Some(now));
            true
        }
    }

    impl ServiceControl for Launchd {
        fn state(&self) -> Result<ServiceState> {
            let out = launchctl(&["print", &format!("{}/{KYBER_LABEL}", domain()?)])?;
            if !out.status.success() {
                // Pas chargé : arrêté (le plist est là) ou absent.
                return Ok(if self.plist.is_file() { ServiceState::Stopped } else { ServiceState::NotInstalled });
            }
            Ok(parse_state(&String::from_utf8_lossy(&out.stdout)))
        }

        fn start(&self) -> Result<()> {
            let domain = domain()?;
            let target = format!("{domain}/{KYBER_LABEL}");
            // Chargé d'abord ; puis lancé, « Démarrer avec l'ordinateur » coupé compris.
            if !launchctl(&["print", &target])?.status.success() {
                let out = launchctl(&["bootstrap", &domain, &self.plist.to_string_lossy()])?;
                anyhow::ensure!(out.status.success(), "launchctl : {}", String::from_utf8_lossy(&out.stderr).trim());
            }
            let out = launchctl(&["kickstart", &target])?;
            anyhow::ensure!(out.status.success(), "launchctl : {}", String::from_utf8_lossy(&out.stderr).trim());
            Ok(())
        }

        fn stop(&self) -> Result<()> {
            let target = format!("{}/{KYBER_LABEL}", domain()?);
            if !launchctl(&["print", &target])?.status.success() {
                return Ok(());
            }
            let out = launchctl(&["bootout", &target])?;
            anyhow::ensure!(out.status.success(), "launchctl : {}", String::from_utf8_lossy(&out.stderr).trim());
            Ok(())
        }

        /// Le processus de Kyber et l'instant de son lancement.
        fn run_id(&self) -> Option<String> {
            let out = launchctl(&["print", &format!("{}/{KYBER_LABEL}", domain().ok()?)]).ok()?;
            let pid = parse_pid(&String::from_utf8_lossy(&out.stdout))?;
            let ps = std::process::Command::new("/bin/ps").env("LC_ALL", "C").env("TZ", "UTC").args(["-o", "lstart=", "-p", &pid.to_string()]).output().ok()?;
            let started = String::from_utf8_lossy(&ps.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
            (!started.is_empty()).then(|| format!("{pid}-{started}"))
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::launchd::{Relaunch, failed, parse_pid, parse_state};
    use crate::service::ServiceState;

    /// Un Admin compilé pour travailler ne prend jamais la Station installée.
    #[test]
    fn only_the_installed_app_looks_for_the_station() {
        use super::{PLIST_ENV, in_app, kyber_plist};
        use std::path::Path;
        assert!(in_app(Path::new("/Applications/KyberNow Station.app/Contents/MacOS/kyber-admin")));
        for exe in ["/code/server/admin/target/debug/kyber-admin", "/code/target/release/kyber-admin", "/x/Contents/MacOS/kyber-admin", "/x/Essai.app/kyber-admin", "kyber-admin"] {
            assert!(!in_app(Path::new(exe)), "{exe}");
        }
        if std::env::var_os(PLIST_ENV).is_none() {
            assert_eq!(kyber_plist(), None);
        }
    }

    #[test]
    fn reads_the_launchctl_state() {
        let print = "gui/501/x = {\n\tactive count = 1\n\tstate = running\n\tpid = 93324\n}";
        assert_eq!(parse_state(print), ServiceState::Running);
        assert_eq!((parse_pid(print), parse_pid("\tstate = not running\n")), (Some(93324), None));
        assert_eq!(parse_state("\tstate = not running\n"), ServiceState::Stopped);
        assert_eq!(parse_state("\tstate = spawn scheduled\n"), ServiceState::Starting);
        assert_eq!(parse_state(""), ServiceState::Unknown);
    }

    /// Relancé après une erreur seulement : ni après un arrêt voulu, ni jamais lancé.
    #[test]
    fn sorti_en_erreur() {
        let print = |state: &str, code: &str| format!("gui/501/x = {{\n\tstate = {state}\n\truns = 3\n\tlast exit code = {code}\n}}");
        assert!(failed(&print("not running", "1")) && failed(&print("not running", "78: EX_CONFIG")));
        assert!(!failed(&print("not running", "0")) && !failed(&print("not running", "(never exited)")));
        assert!(!failed(&print("running", "1")) && !failed(&print("spawn scheduled", "1")) && !failed(""));
    }

    /// Chaque relance attend deux fois plus que la précédente, dix minutes au
    /// plus ; un long moment sans arrêt remet à zéro.
    #[test]
    fn relances_de_plus_en_plus_espacees() {
        let start = std::time::Instant::now();
        let at = |s: u64| start + std::time::Duration::from_secs(s);
        let mut r = Relaunch::default();
        let mut launched = Vec::new();
        for s in (0..4000).step_by(5) {
            if r.due(true, at(s)) {
                launched.push(s);
            }
        }
        let waits: Vec<u64> = launched.windows(2).map(|w| w[1] - w[0]).collect();
        assert_eq!((launched[0], &waits[..8]), (5, &[15, 25, 45, 85, 165, 325, 605, 605][..]));
        // Reparti un instant : la suite, pas le début.
        assert!(!r.due(false, at(4000)) && !r.due(true, at(4005)) && !r.due(true, at(4010)));
        // Dix minutes de marche, puis un arrêt.
        assert!(!r.due(false, at(5000)) && !r.due(true, at(5005)) && r.due(true, at(5010)));
        // Démarrage avec l'ordinateur, ou arrêt voulu : jamais.
        assert!((6000..9000).step_by(5).all(|s| !r.due(false, at(s))));
    }
}

#[cfg(test)]
mod preferred_tests {
    use super::preferred_among;

    const IFCONFIG: &str = "en0: flags=8863<UP>\n\tinet 192.168.1.49 netmask 0xffffff00 broadcast 192.168.1.255\n\
en8: flags=8863<UP>\n\tinet 192.168.1.105 netmask 0xffffff00 broadcast 192.168.1.255\n";

    #[test]
    fn ethernet_for_a_device_of_the_same_network() {
        let lan = "192.168.1.105".parse().unwrap();
        let pc = "192.168.1.100".parse().unwrap();
        let wifi = Some("192.168.1.49".parse().unwrap());
        assert_eq!(preferred_among(IFCONFIG, lan, pc, wifi).as_deref(), Some("192.168.1.105"));
        // Adresse IPv4 mappée (écoute double pile).
        let mapped = "::ffff:192.168.1.100".parse().unwrap();
        assert_eq!(preferred_among(IFCONFIG, lan, mapped, wifi).as_deref(), Some("192.168.1.105"));
        // Déjà appelée par l'Ethernet : rien à changer.
        assert_eq!(preferred_among(IFCONFIG, lan, pc, Some("192.168.1.105".parse().unwrap())), None);
        // Autre réseau (VPN, Internet, relais local) : rien.
        assert_eq!(preferred_among(IFCONFIG, lan, "100.64.0.3".parse().unwrap(), wifi), None);
        assert_eq!(preferred_among(IFCONFIG, lan, "127.0.0.1".parse().unwrap(), wifi), None);
        assert_eq!(preferred_among(IFCONFIG, lan, "fe80::1".parse().unwrap(), wifi), None);
        // Adresse principale introuvable dans ifconfig : rien.
        assert_eq!(preferred_among(IFCONFIG, "10.0.0.2".parse().unwrap(), pc, wifi), None);
    }
}
