//! « Rester éveillé » : l'ordinateur ne se met pas en veille et n'éteint pas
//! son écran (ce qui verrouillerait la session) tant que quelqu'un s'en sert à
//! distance, ou que le prêt est activé (docs/pret.md). Une seule décision
//! ([`wanted`]), un seul mécanisme par système, relu chaque seconde.
//!
//! Rendu à coup sûr, même si Admin s'arrête d'un coup :
//! - Windows : `SetThreadExecutionState` d'un fil d'Admin, que Windows lève
//!   avec lui ;
//! - Mac : `caffeinate -w <Admin>`, qui sort avec Admin ;
//! - Linux : `systemd-inhibit` (veille, rabat, inactivité pour logind et KDE)
//!   et `gnome-session-inhibit` (GNOME ne lit pas l'inactivité de logind),
//!   tenus par `cat` au bout d'un tube d'Admin : le tube se ferme avec lui.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::AppState;

/// `[power]` de kyber-admin.toml.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowerSettings {
    /// « Rester éveillé pendant une session » : oui au départ.
    #[serde(default = "yes")]
    pub stay_awake: bool,
}

fn yes() -> bool {
    true
}

impl Default for PowerSettings {
    fn default() -> Self {
        PowerSettings { stay_awake: true }
    }
}

/// Faut-il garder l'ordinateur éveillé en ce moment ?
pub fn wanted(s: &AppState) -> bool {
    let (session, lend) = {
        let settings = s.settings.lock().unwrap();
        (settings.power.stay_awake, settings.lend.enabled)
    };
    // Le prêt activé attend un ami à tout moment.
    lend || (session && (s.activity.live().is_some() || s.share.guest_count() > 0 || s.lend.loan().is_some()))
}

/// Chaque seconde ; une session sans nouvelles finit d'elle-même
/// (`activity::HEARTBEAT_GRACE`), et l'éveil avec elle.
pub fn supervise(s: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            hold(wanted(&s));
        }
    });
}

/// Garde l'ordinateur éveillé, ou le rend à son système.
pub fn hold(on: bool) {
    platform::hold(on);
}

#[cfg(windows)]
mod platform {
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};

    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};

    static AWAKE: Mutex<Option<Sender<()>>> = Mutex::new(None);

    pub fn hold(on: bool) {
        let mut awake = AWAKE.lock().unwrap();
        match (on, awake.is_some()) {
            (true, false) => {
                // L'état tient au fil qui le pose.
                let (tx, rx) = channel::<()>();
                std::thread::spawn(move || {
                    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
                    let _ = rx.recv();
                    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
                });
                *awake = Some(tx);
                tracing::info!("veille et extinction de l'écran empêchées");
            }
            (false, true) => {
                *awake = None;
                tracing::info!("veille rendue à Windows");
            }
            _ => {}
        }
    }
}

#[cfg(unix)]
mod platform {
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Les programmes qui tiennent l'éveil.
    #[derive(Default)]
    pub struct Held {
        children: Vec<Child>,
        /// Aucun n'a tenu : pas de nouvel essai à chaque seconde.
        retry_at: Option<Instant>,
    }

    static AWAKE: Mutex<Held> = Mutex::new(Held { children: Vec::new(), retry_at: None });

    pub fn hold(on: bool) {
        AWAKE.lock().unwrap().set(on, commands);
    }

    impl Held {
        pub fn set(&mut self, on: bool, commands: impl FnOnce() -> Vec<Command>) {
            if !on {
                if !self.children.is_empty() {
                    tracing::info!("veille rendue à l'ordinateur");
                }
                self.release();
                self.retry_at = None;
                return;
            }
            // Un programme sorti de lui-même (arrêté à la main, pas de session GNOME) ne tient plus rien.
            self.children.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
            if !self.children.is_empty() || self.retry_at.is_some_and(|at| Instant::now() < at) {
                return;
            }
            self.retry_at = Some(Instant::now() + Duration::from_secs(60));
            for mut command in commands() {
                match command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                    Ok(child) => self.children.push(child),
                    Err(e) => tracing::debug!("éveil : {} : {e}", command.get_program().to_string_lossy()),
                }
            }
            if self.children.is_empty() {
                tracing::warn!("aucun moyen d'empêcher la veille sur cet ordinateur");
            } else {
                tracing::info!("veille et extinction de l'écran empêchées");
            }
        }

        fn release(&mut self) {
            for mut child in self.children.drain(..) {
                // Le tube fermé, `cat` sort, et son parent avec lui ; sinon, de force.
                drop(child.stdin.take());
                let _ = child.kill();
                let _ = child.wait();
            }
        }

        #[cfg(test)]
        pub fn pids(&self) -> Vec<u32> {
            self.children.iter().map(Child::id).collect()
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            self.release();
        }
    }

    #[cfg(target_os = "macos")]
    fn commands() -> Vec<Command> {
        let mut c = Command::new("/usr/bin/caffeinate");
        c.args(["-d", "-i", "-m", "-s", "-w", &std::process::id().to_string()]);
        vec![c]
    }

    #[cfg(not(target_os = "macos"))]
    fn commands() -> Vec<Command> {
        let why = crate::i18n::Msg::new("awake.why").text();
        let mut logind = Command::new("systemd-inhibit");
        logind.args(["--what=sleep:idle:handle-lid-switch", "--who=KyberNow", &format!("--why={why}"), "--mode=block", "cat"]);
        let mut gnome = Command::new("gnome-session-inhibit");
        gnome.args(["--inhibit", "idle:suspend", "--reason", &why, "--app-id", crate::mac::STATION_ID, "cat"]);
        vec![logind, gnome]
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;

    use super::*;
    use crate::activity::DeviceInfo;

    fn state() -> AppState {
        let dir = std::env::temp_dir().join(format!("kn-eveil-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        AppState::for_tests(dir, crate::service::platform())
    }

    #[test]
    fn eveille_pendant_une_session_ou_pret_active() {
        let s = state();
        assert!(!wanted(&s), "personne");
        let ipad = DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: None, os: None, app: None };
        s.activity.begin(Some(ipad.clone()), "ipad", None, None);
        assert!(wanted(&s));
        s.settings.lock().unwrap().power.stay_awake = false;
        assert!(!wanted(&s), "réglage coupé");
        // Le prêt activé garde l'ordinateur prêt pour un ami, réglage ou non.
        s.settings.lock().unwrap().lend.enabled = true;
        assert!(wanted(&s));
        s.settings.lock().unwrap().lend.enabled = false;
        s.settings.lock().unwrap().power.stay_awake = true;
        s.activity.end("ipad", Some("ipad"), None);
        assert!(!wanted(&s), "session finie");
        let _ = std::fs::remove_dir_all(&s.data_dir);
    }

    #[test]
    fn tenu_repris_s_il_meurt_et_rendu() {
        let alive = |pid: u32| unsafe { libc::kill(pid as i32, 0) } == 0;
        let cat = || vec![Command::new("cat")];
        let mut held = platform::Held::default();
        held.set(true, cat);
        let pid = held.pids()[0];
        held.set(true, || panic!("déjà tenu"));
        assert!(alive(pid));
        held.set(false, cat);
        assert!(held.pids().is_empty() && !alive(pid));
        // Sorti de lui-même : pas relancé à chaque seconde.
        held.set(true, || vec![Command::new("true")]);
        std::thread::sleep(Duration::from_millis(300));
        held.set(true, || panic!("trop tôt"));
        assert!(held.pids().is_empty());
        held.set(false, cat);
        held.set(true, cat);
        assert_eq!(held.pids().len(), 1);
    }
}
