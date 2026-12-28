//! « Démarrer la Station avec l'ordinateur » : le vrai réglage du système, lu
//! et changé là où il est, sans copie dans les réglages d'Admin. C'est aussi
//! celui de l'icône (« Démarrer avec l'ordinateur ») et de l'installateur.
//!
//! - Windows : démarrage automatique des services `kyber` et `kyber-admin`, et
//!   clé Run de l'icône ;
//! - Mac : `RunAtLoad` des LaunchAgents de la Station (Kyber, Admin, icône), et
//!   leur `KeepAlive` : `SuccessfulExit` les fait démarrer à lui seul, quoi que
//!   dise `RunAtLoad`. Coupé, `Crashed` le remplace (relance après un plantage) ;
//! - Linux : les services de l'utilisateur voulus par `graphical-session.target`.
//!   Le paquet les active pour tous les comptes : ce compte-ci les refuse par un
//!   lien vers `/dev/null` du même nom, que systemd fait passer devant. L'icône,
//!   elle, démarre toujours : c'est par elle qu'on lance la Station.
//!
//! La Station en marche n'est pas touchée : le réglage vaut au démarrage suivant.

use anyhow::Result;

pub trait Autostart: Send + Sync {
    /// `None` : ne se lit pas, ou n'existe pas ici.
    fn state(&self) -> Option<bool>;
    fn set(&self, on: bool) -> Result<()>;
}

/// Développement et essais.
#[cfg(not(windows))]
pub struct Simulated(std::sync::atomic::AtomicBool);

#[cfg(not(windows))]
impl Default for Simulated {
    fn default() -> Self {
        Simulated(std::sync::atomic::AtomicBool::new(true))
    }
}

#[cfg(not(windows))]
impl Autostart for Simulated {
    fn state(&self) -> Option<bool> {
        Some(self.0.load(std::sync::atomic::Ordering::SeqCst))
    }
    fn set(&self, on: bool) -> Result<()> {
        self.0.store(on, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

pub fn platform() -> Box<dyn Autostart> {
    #[cfg(windows)]
    {
        Box::new(windows::Services)
    }
    #[cfg(target_os = "macos")]
    if let Some(dir) = crate::mac::kyber_plist().and_then(|p| p.parent()) {
        return Box::new(mac::Agents::new(dir));
    }
    #[cfg(target_os = "linux")]
    if let Some(kyber) = crate::linux::kyber_unit() {
        return Box::new(linux::Units { units: vec![crate::linux::admin_unit(), kyber.to_string()] });
    }
    #[cfg(not(windows))]
    {
        Box::new(Simulated::default())
    }
}

#[cfg(windows)]
mod windows {
    use anyhow::{Context, Result};
    use windows_service::service::{ServiceAccess, ServiceStartType};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
    use windows_sys::Win32::System::Services::{
        ChangeServiceConfigW, CloseServiceHandle, OpenSCManagerW, OpenServiceW, SC_MANAGER_CONNECT, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG, SERVICE_DEMAND_START, SERVICE_NO_CHANGE,
    };

    use super::Autostart;

    const SERVICES: [&str; 2] = [crate::service::KYBER_SERVICE, crate::winsvc::SERVICE_NAME];
    /// La même valeur que l'installateur et l'icône.
    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VALUE: &str = "KyberNow";

    pub struct Services;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn automatic(name: &str) -> Result<bool> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
        let start = manager.open_service(name, ServiceAccess::QUERY_CONFIG)?.query_config()?.start_type;
        Ok(start == ServiceStartType::AutoStart)
    }

    fn set_automatic(name: &str, on: bool) -> Result<()> {
        let start = if on { SERVICE_AUTO_START } else { SERVICE_DEMAND_START };
        let null = std::ptr::null();
        unsafe {
            let manager = OpenSCManagerW(null, null, SC_MANAGER_CONNECT);
            if manager.is_null() {
                return Err(std::io::Error::last_os_error()).context("gestionnaire de services");
            }
            let service = OpenServiceW(manager, wide(name).as_ptr(), SERVICE_CHANGE_CONFIG);
            let mut done = Err(std::io::Error::last_os_error());
            if !service.is_null() {
                // Le type de démarrage seul : le reste ne change pas.
                let ok = ChangeServiceConfigW(service, SERVICE_NO_CHANGE, start, SERVICE_NO_CHANGE, null, null, std::ptr::null_mut(), null, null, null, null);
                done = if ok == 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) };
                CloseServiceHandle(service);
            }
            CloseServiceHandle(manager);
            done.with_context(|| format!("démarrage du service {name}"))
        }
    }

    /// L'icône à l'ouverture de session, pour tous les comptes.
    fn set_icon(on: bool) -> Result<()> {
        let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
        let code = if on {
            let tray = std::env::current_exe()?.parent().and_then(|d| d.parent()).map(|d| d.join("tray").join("kybernow-tray.exe")).filter(|t| t.exists());
            // Une Station sans icône n'a rien à lancer.
            let Some(tray) = tray else { return Ok(()) };
            let data = wide(&format!("\"{}\"", tray.display()));
            unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) }
        } else {
            match unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr()) } {
                2 => 0, // ERROR_FILE_NOT_FOUND : déjà absente
                code => code,
            }
        };
        if code == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code as i32)).context("icône à l'ouverture de session") }
    }

    impl Autostart for Services {
        fn state(&self) -> Option<bool> {
            let mut all = true;
            for name in SERVICES {
                all &= automatic(name).ok()?;
            }
            Some(all)
        }

        fn set(&self, on: bool) -> Result<()> {
            for name in SERVICES {
                set_automatic(name, on)?;
            }
            set_icon(on)
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use anyhow::{Context, Result};

    use super::Autostart;
    use crate::mac::{ADMIN_LABEL, KYBER_LABEL, MENUBAR_LABEL};

    /// Les LaunchAgents de la Station, dans le dossier de celui de Kyber.
    pub struct Agents {
        dir: PathBuf,
        /// `kybernow.json`, où l'installateur relit ce choix.
        record: Option<PathBuf>,
    }

    /// La valeur d'une clé (`Dictionnaire.Clé`) ; `None` : absente.
    fn value(plist: &Path, key: &str) -> Option<String> {
        let out = Command::new("/usr/bin/plutil").args(["-extract", key, "raw", "-o", "-"]).arg(plist).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// launchd lance-t-il ce service à l'ouverture de session ?
    fn starts(plist: &Path) -> bool {
        value(plist, "RunAtLoad").as_deref() == Some("true")
            // Une condition sur la sortie suppose un premier lancement : launchd le fait.
            || value(plist, "KeepAlive.SuccessfulExit").is_some()
            || value(plist, "KeepAlive").as_deref() == Some("true")
    }

    fn set_starts(plist: &Path, on: bool) -> Result<()> {
        // Écrit à côté puis renommé : jamais un service à moitié écrit.
        let next = plist.with_extension("plist.kybernow");
        let replace = |from: &Path, args: [&str; 3]| -> Result<()> {
            let out = Command::new("/usr/bin/plutil").arg("-replace").args(args).arg("-o").arg(&next).arg(from).output().context("plutil")?;
            anyhow::ensure!(out.status.success(), "{} : {}{}", plist.display(), String::from_utf8_lossy(&out.stdout).trim(), String::from_utf8_lossy(&out.stderr).trim());
            Ok(())
        };
        let mut done = replace(plist, ["RunAtLoad", "-bool", if on { "YES" } else { "NO" }]);
        // L'icône n'a pas de relance automatique.
        if done.is_ok() && value(plist, "KeepAlive").is_some() {
            done = replace(&next, ["KeepAlive", "-json", if on { r#"{"SuccessfulExit":false}"# } else { r#"{"Crashed":true}"# }]);
        }
        if let Err(e) = done {
            let _ = std::fs::remove_file(&next);
            return Err(e);
        }
        std::fs::rename(&next, plist).with_context(|| plist.display().to_string())
    }

    impl Agents {
        pub fn new(dir: &Path) -> Self {
            let home = crate::system::home();
            // Une Station d'essai (services ailleurs) n'y touche pas.
            let record = (dir == home.join("Library/LaunchAgents")).then(|| home.join("Library/Application Support/KyberNow/Station/kybernow.json"));
            Agents { dir: dir.to_path_buf(), record }
        }

        fn note(&self, on: bool) -> Result<()> {
            let Some(path) = self.record.as_deref().filter(|p| p.is_file()) else { return Ok(()) };
            let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
            record["start_with_mac"] = on.into();
            Ok(crate::durable::write(path, serde_json::to_vec_pretty(&record)?)?)
        }

        fn plists(&self) -> impl Iterator<Item = PathBuf> {
            [KYBER_LABEL, ADMIN_LABEL, MENUBAR_LABEL].into_iter().map(|l| self.dir.join(format!("{l}.plist"))).filter(|p| p.is_file()).collect::<Vec<_>>().into_iter()
        }
    }

    impl Autostart for Agents {
        fn state(&self) -> Option<bool> {
            // Kyber et Admin : sans l'un des deux, l'ordinateur ne se joint pas.
            let mut all = None;
            for label in [KYBER_LABEL, ADMIN_LABEL] {
                let plist = self.dir.join(format!("{label}.plist"));
                if plist.is_file() {
                    all = Some(starts(&plist) && all.unwrap_or(true));
                }
            }
            all
        }

        fn set(&self, on: bool) -> Result<()> {
            for plist in self.plists() {
                set_starts(&plist, on)?;
            }
            if let Err(e) = self.note(on) {
                tracing::warn!("démarrage avec le Mac pas noté pour l'installateur : {e:#}");
            }
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn le_demarrage_se_lit_et_se_change() {
            let dir = std::env::temp_dir().join(format!("kn-demarrage-{}", rand::random::<u64>()));
            std::fs::create_dir_all(&dir).unwrap();
            let record = dir.join("kybernow.json");
            std::fs::write(&record, r#"{"console_port":9443,"start_with_mac":true}"#).unwrap();
            let agents = Agents { dir: dir.clone(), record: Some(record.clone()) };
            assert_eq!(agents.state(), None, "pas de Station ici");
            // Comme les écrit l'installateur ; l'icône n'a pas de `KeepAlive`.
            let write = |label: &str, run: bool| {
                let keep = if label == MENUBAR_LABEL { "" } else { "<key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>" };
                let text = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>{label}</string><key>RunAtLoad</key><{run}/>{keep}<key>ThrottleInterval</key><integer>5</integer></dict></plist>\n"
                );
                std::fs::write(dir.join(format!("{label}.plist")), text).unwrap();
            };
            for label in [KYBER_LABEL, ADMIN_LABEL, MENUBAR_LABEL] {
                write(label, true);
            }
            assert_eq!(agents.state(), Some(true));
            agents.set(false).unwrap();
            assert_eq!(agents.state(), Some(false));
            for plist in agents.plists() {
                assert!(!starts(&plist), "{}", plist.display());
                let relaunch = value(&plist, "KeepAlive.Crashed");
                assert_eq!(relaunch.as_deref(), (!plist.to_string_lossy().contains(MENUBAR_LABEL)).then_some("true"), "relancé après un plantage");
                assert!(std::fs::read_to_string(&plist).unwrap().contains("<integer>5</integer>"), "le reste est gardé");
            }
            // `RunAtLoad` coupé seul (icône et installateur d'avant) : la Station démarre quand même.
            write(KYBER_LABEL, false);
            write(ADMIN_LABEL, false);
            assert_eq!(agents.state(), Some(true));
            agents.set(false).unwrap();
            assert_eq!(agents.state(), Some(false));
            // L'un des deux seulement : l'ordinateur ne se joindrait pas.
            write(KYBER_LABEL, true);
            assert_eq!(agents.state(), Some(false));
            agents.set(true).unwrap();
            assert_eq!(agents.state(), Some(true));
            assert_eq!(value(&dir.join(format!("{ADMIN_LABEL}.plist")), "KeepAlive.SuccessfulExit").as_deref(), Some("false"));
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4, "rien ne traîne");
            agents.set(false).unwrap();
            let noted: serde_json::Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
            assert_eq!(noted, serde_json::json!({ "console_port": 9443, "start_with_mac": false }));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

#[cfg(any(target_os = "linux", all(test, unix)))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use anyhow::{Context, Result};

    use super::Autostart;

    const SESSION: &str = "graphical-session.target";

    pub struct Units {
        pub units: Vec<String>,
    }

    fn systemctl(args: &[&str]) -> Result<std::process::Output> {
        Command::new("systemctl").arg("--user").args(args).output().context("systemctl --user")
    }

    /// Ce que systemd lancera vraiment avec la session.
    fn all_wanted(units: &[String]) -> Option<bool> {
        let out = systemctl(&["show", "--property=Wants", "--value", SESSION]).ok().filter(|o| o.status.success())?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        Some(units.iter().all(|u| text.split_whitespace().any(|w| w == u)))
    }

    fn wants_dir() -> Result<PathBuf> {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
        let config = config.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))).context("HOME")?;
        Ok(config.join("systemd/user").join(format!("{SESSION}.wants")))
    }

    fn is_refusal(link: &Path) -> bool {
        std::fs::read_link(link).is_ok_and(|to| to == Path::new("/dev/null"))
    }

    /// Refuse un service à l'ouverture de session de ce compte (il se lance
    /// toujours à la main), ou lève ce refus.
    pub fn refuse(dir: &Path, unit: &str, refused: bool) -> Result<()> {
        let link = dir.join(unit);
        if refused == is_refusal(&link) {
            return Ok(());
        }
        if refused {
            std::fs::create_dir_all(dir)?;
            // Le lien d'une activation par ce compte laisse la place.
            if link.symlink_metadata().is_ok() {
                std::fs::remove_file(&link)?;
            }
            std::os::unix::fs::symlink("/dev/null", &link)
        } else {
            std::fs::remove_file(&link)
        }
        .with_context(|| link.display().to_string())
    }

    impl Autostart for Units {
        fn state(&self) -> Option<bool> {
            all_wanted(&self.units)
        }

        fn set(&self, on: bool) -> Result<()> {
            let dir = wants_dir()?;
            for unit in &self.units {
                refuse(&dir, unit, !on)?;
            }
            systemctl(&["daemon-reload"])?;
            if on && self.state() != Some(true) {
                // Jamais activés, ou plus : pour ce compte.
                let units: Vec<&str> = self.units.iter().map(String::as_str).collect();
                let out = systemctl(&[&["enable"], units.as_slice()].concat())?;
                anyhow::ensure!(out.status.success(), "systemctl enable : {}", String::from_utf8_lossy(&out.stderr).trim());
            }
            anyhow::ensure!(self.state() == Some(on), "systemd n'a pas pris le changement");
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn un_refus_se_pose_et_se_leve() {
            let dir = std::env::temp_dir().join(format!("kn-wants-{}", rand::random::<u64>()));
            let link = dir.join("a.service");
            refuse(&dir, "a.service", false).unwrap();
            assert!(link.symlink_metadata().is_err());
            for _ in 0..2 {
                refuse(&dir, "a.service", true).unwrap();
                assert!(is_refusal(&link));
            }
            refuse(&dir, "a.service", false).unwrap();
            assert!(link.symlink_metadata().is_err());
            // Activé par ce compte : le refus prend sa place ; lever un refus absent ne retire rien.
            std::os::unix::fs::symlink("/usr/lib/systemd/user/a.service", &link).unwrap();
            refuse(&dir, "a.service", false).unwrap();
            assert!(link.symlink_metadata().is_ok());
            refuse(&dir, "a.service", true).unwrap();
            assert!(is_refusal(&link));
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
