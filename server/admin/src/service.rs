//! Pilotage du service Windows `kyber`, du LaunchAgent de Kyber sur une
//! Station Mac (`mac.rs`), ou de son service systemd sur une Station Linux
//! (`linux.rs`).
//!
//! Sur les autres systèmes (développement sur Mac), un service simulé garde
//! son état en mémoire pour pouvoir tester l'interface.

use anyhow::Result;
use serde::Serialize;

pub const KYBER_SERVICE: &str = "kyber";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Running,
    Stopped,
    Starting,
    Stopping,
    NotInstalled,
    Unknown,
}

pub trait ServiceControl: Send + Sync {
    fn state(&self) -> Result<ServiceState>;
    fn start(&self) -> Result<()>;
    fn stop(&self) -> Result<()>;
    /// Ce qui distingue ce lancement de Kyber de tous les autres, redémarrage
    /// de l'ordinateur compris ; `None` s'il est arrêté, ou si rien ne le dit.
    fn run_id(&self) -> Option<String> {
        None
    }
    fn is_simulated(&self) -> bool {
        false
    }
}

/// Arrête le service, attend qu'il soit arrêté, puis le redémarre. Sous
/// Windows, comme « Redémarrer la Station » (STWIN-45) : un service bloqué en
/// cours d'arrêt est arrêté de force au bout de 30 s.
pub async fn restart(control: &dyn ServiceControl) -> Result<()> {
    #[cfg(windows)]
    {
        let _ = control;
        tokio::task::spawn_blocking(|| crate::station::restart_service(KYBER_SERVICE)).await?
    }
    #[cfg(not(windows))]
    restart_by_state(control).await
}

#[cfg(not(windows))]
async fn restart_by_state(control: &dyn ServiceControl) -> Result<()> {
    if control.state()? != ServiceState::Stopped {
        control.stop()?;
    }
    for _ in 0..60 {
        if control.state()? == ServiceState::Stopped {
            return control.start();
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    anyhow::bail!("le service ne s'est pas arrêté au bout de 30 s")
}

pub fn platform() -> Box<dyn ServiceControl> {
    #[cfg(windows)]
    {
        Box::new(windows::WindowsService)
    }
    // Station Mac : Kyber en LaunchAgent (docs/station-macos.md).
    #[cfg(target_os = "macos")]
    if let Some(plist) = crate::mac::kyber_plist() {
        return Box::new(crate::mac::Launchd { plist: plist.to_path_buf() });
    }
    // Station Linux : Kyber en service systemd de l'utilisateur (docs/station-linux.md).
    #[cfg(target_os = "linux")]
    if let Some(unit) = crate::linux::kyber_unit() {
        return Box::new(crate::linux::Systemd { unit: unit.to_string() });
    }
    #[cfg(not(windows))]
    {
        Box::new(Simulated::default())
    }
}

#[cfg(not(windows))]
#[derive(Default)]
pub struct Simulated {
    running: std::sync::Mutex<bool>,
    runs: std::sync::atomic::AtomicU32,
}

#[cfg(not(windows))]
impl ServiceControl for Simulated {
    fn state(&self) -> Result<ServiceState> {
        Ok(if *self.running.lock().unwrap() { ServiceState::Running } else { ServiceState::Stopped })
    }
    fn start(&self) -> Result<()> {
        if !std::mem::replace(&mut *self.running.lock().unwrap(), true) {
            self.runs.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        tracing::info!("(simulé) démarrage du service {KYBER_SERVICE}");
        Ok(())
    }
    fn stop(&self) -> Result<()> {
        *self.running.lock().unwrap() = false;
        tracing::info!("(simulé) arrêt du service {KYBER_SERVICE}");
        Ok(())
    }
    fn run_id(&self) -> Option<String> {
        self.running.lock().unwrap().then(|| format!("simulé-{}", self.runs.load(std::sync::atomic::Ordering::SeqCst)))
    }
    fn is_simulated(&self) -> bool {
        true
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::OsStr;

    use anyhow::{Context, Result};
    use windows_service::service::{ServiceAccess, ServiceState as WinState};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};

    use super::{KYBER_SERVICE, ServiceControl, ServiceState};

    pub struct WindowsService;

    /// Code Windows ERROR_SERVICE_DOES_NOT_EXIST.
    const SERVICE_DOES_NOT_EXIST: i32 = 1060;

    fn open(access: ServiceAccess) -> Result<Option<windows_service::service::Service>> {
        let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)
            .context("connexion au gestionnaire de services")?;
        match manager.open_service(KYBER_SERVICE, access) {
            Ok(s) => Ok(Some(s)),
            Err(windows_service::Error::Winapi(e))
                if e.raw_os_error() == Some(SERVICE_DOES_NOT_EXIST) =>
            {
                Ok(None)
            }
            Err(e) => Err(e).context("ouverture du service kyber"),
        }
    }

    impl ServiceControl for WindowsService {
        fn state(&self) -> Result<ServiceState> {
            let Some(service) = open(ServiceAccess::QUERY_STATUS)? else {
                return Ok(ServiceState::NotInstalled);
            };
            Ok(match service.query_status()?.current_state {
                WinState::Running => ServiceState::Running,
                WinState::Stopped => ServiceState::Stopped,
                WinState::StartPending | WinState::ContinuePending => ServiceState::Starting,
                WinState::StopPending | WinState::PausePending => ServiceState::Stopping,
                _ => ServiceState::Unknown,
            })
        }

        fn start(&self) -> Result<()> {
            let service = open(ServiceAccess::START)?.context("service kyber non installé")?;
            service.start::<&OsStr>(&[]).context("démarrage du service kyber")?;
            Ok(())
        }

        fn stop(&self) -> Result<()> {
            let service = open(ServiceAccess::STOP)?.context("service kyber non installé")?;
            service.stop().context("arrêt du service kyber")?;
            Ok(())
        }

        /// Le processus du service et l'instant de sa création.
        fn run_id(&self) -> Option<String> {
            use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
            use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
            let pid = open(ServiceAccess::QUERY_STATUS).ok()??.query_status().ok()?.process_id.filter(|p| *p != 0)?;
            let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok = unsafe {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if process.is_null() {
                    return None;
                }
                let ok = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
                CloseHandle(process);
                ok
            };
            (ok != 0).then(|| format!("{pid}-{:x}{:08x}", created.dwHighDateTime, created.dwLowDateTime))
        }
    }
}
