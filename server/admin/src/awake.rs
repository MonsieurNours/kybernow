//! Veille : l'ordinateur reste allumé tant que quelqu'un s'en sert à distance,
//! ou que le prêt est activé (docs/pret.md). Une seule décision ([`wanted`]), un
//! seul mécanisme par système, relu chaque seconde.
//!
//! - **Session** (« Rester éveillé pendant une session ») : ni veille ni écran
//!   éteint d'eux-mêmes. La personne devant l'ordinateur garde la main : mettre
//!   en veille et fermer le rabat marchent toujours.
//! - **Prêt activé** : aussi le rabat et la mise en veille, un ami peut venir.
//! - **Session, réglage coupé** : l'écran seul, là où il se tient à part
//!   (Windows, où l'image se fige avec lui). Mac et Linux ne séparent pas les
//!   deux : tout suit les réglages du système.
//!
//! Rendu à coup sûr, même si Admin s'arrête d'un coup :
//! - Windows : `SetThreadExecutionState` d'un fil d'Admin, que Windows lève
//!   avec lui ;
//! - Mac : `caffeinate -w <Admin>`, qui sort avec Admin ;
//! - Linux : `systemd-inhibit` (logind) et `gnome-session-inhibit` (GNOME ne
//!   lit pas l'inactivité de logind), tenus par `cat` au bout d'un tube
//!   d'Admin : le tube se ferme avec lui. KDE garde l'écran allumé avec
//!   logind, mais met quand même l'ordinateur en veille : son gestionnaire
//!   d'énergie se demande à part ([`power_management`]).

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

/// Ce qui est tenu, du moins au plus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Nothing,
    /// L'écran allumé ; l'ordinateur suit ses réglages de veille.
    Screen,
    /// Ni veille ni écran éteint par inactivité.
    Session,
    /// Aucune veille, même demandée.
    Lend,
}

/// Que faut-il tenir en ce moment ?
pub fn wanted(s: &AppState) -> Hold {
    let (stay_awake, lend) = {
        let settings = s.settings.lock().unwrap();
        (settings.power.stay_awake, settings.lend.enabled)
    };
    // Le prêt activé attend un ami à tout moment.
    if lend || s.lend.loan().is_some() {
        return Hold::Lend;
    }
    match (s.activity.live().is_some() || s.share.guest_count() > 0 || s.display.extra().is_some(), stay_awake) {
        (false, _) => Hold::Nothing,
        (true, true) => Hold::Session,
        (true, false) => Hold::Screen,
    }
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

/// Tient ce qu'il faut, ou rend l'ordinateur à son système.
pub fn hold(what: Hold) {
    platform::hold(what);
}

#[cfg(windows)]
mod platform {
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};

    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};

    use super::Hold;

    static HELD: Mutex<Option<(u32, Sender<()>)>> = Mutex::new(None);

    pub fn hold(what: Hold) {
        let flags = match what {
            Hold::Nothing => 0,
            Hold::Screen => ES_DISPLAY_REQUIRED,
            // Windows n'empêche jamais une veille demandée par la personne.
            Hold::Session | Hold::Lend => ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED,
        };
        let mut held = HELD.lock().unwrap();
        if held.as_ref().map_or(0, |(f, _)| *f) == flags {
            return;
        }
        if flags == 0 {
            *held = None;
            tracing::info!("veille rendue à Windows");
            return;
        }
        // L'état tient au fil qui le pose ; l'ancien fil rend le sien.
        let (tx, rx) = channel::<()>();
        std::thread::spawn(move || {
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | flags) };
            let _ = rx.recv();
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        });
        *held = Some((flags, tx));
        tracing::info!("{}", if flags & ES_SYSTEM_REQUIRED != 0 { "veille et extinction de l'écran empêchées" } else { "extinction de l'écran empêchée" });
    }
}

#[cfg(unix)]
mod platform {
    use std::process::{Child, Command, Stdio};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use super::Hold;

    /// Les programmes qui tiennent l'éveil.
    pub struct Held {
        what: Hold,
        children: Vec<Child>,
        /// Aucun n'a tenu : pas de nouvel essai à chaque seconde.
        retry_at: Option<Instant>,
    }

    static AWAKE: Mutex<Held> = Mutex::new(Held::new());

    pub fn hold(what: Hold) {
        AWAKE.lock().unwrap().set(what, |what| if cfg!(target_os = "macos") { mac(what) } else { linux(what) });
        #[cfg(target_os = "linux")]
        super::power_management::hold(matches!(what, Hold::Session | Hold::Lend));
    }

    impl Held {
        pub const fn new() -> Self {
            Held { what: Hold::Nothing, children: Vec::new(), retry_at: None }
        }

        pub fn set(&mut self, what: Hold, commands: impl FnOnce(Hold) -> Vec<Command>) {
            // L'écran seul ne se tient pas à part de la veille ici.
            let what = if what == Hold::Screen { Hold::Nothing } else { what };
            if what != self.what {
                self.release();
                self.retry_at = None;
                self.what = what;
                if what == Hold::Nothing {
                    tracing::info!("veille rendue à l'ordinateur");
                }
            }
            if what == Hold::Nothing {
                return;
            }
            // Un programme sorti de lui-même (arrêté à la main, pas de session GNOME) ne tient plus rien.
            self.children.retain_mut(|c| matches!(c.try_wait(), Ok(None)));
            if !self.children.is_empty() || self.retry_at.is_some_and(|at| Instant::now() < at) {
                return;
            }
            self.retry_at = Some(Instant::now() + Duration::from_secs(60));
            for mut command in commands(what) {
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

    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn mac(what: Hold) -> Vec<Command> {
        let mut c = Command::new("/usr/bin/caffeinate");
        // Écran et inactivité ; pour le prêt, aussi le disque et toute veille sur secteur.
        c.args(["-d", "-i"]);
        if what == Hold::Lend {
            c.args(["-m", "-s"]);
        }
        c.args(["-w", &std::process::id().to_string()]);
        vec![c]
    }

    #[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
    pub fn linux(what: Hold) -> Vec<Command> {
        // Bloquer `sleep` ou `suspend` interdirait aussi « Mettre en veille » ;
        // `idle` suffit contre la veille automatique de GNOME, et garde l'écran
        // allumé sous KDE (sa veille automatique : `power_management`).
        let (logind, gnome) = if what == Hold::Lend { ("--what=sleep:idle:handle-lid-switch", "idle:suspend") } else { ("--what=idle", "idle") };
        let why = crate::i18n::Msg::new("awake.why").text();
        let mut a = Command::new("systemd-inhibit");
        a.args([logind, "--who=KyberNow", &format!("--why={why}"), "--mode=block", "cat"]);
        let mut b = Command::new("gnome-session-inhibit");
        b.args(["--inhibit", gnome, "--reason", &why, "--app-id", crate::mac::STATION_ID, "cat"]);
        vec![a, b]
    }
}

/// `org.freedesktop.PowerManagement.Inhibit` : la veille automatique de KDE
/// (et d'Xfce). Celle que demande la personne reste possible. GNOME n'a pas ce
/// service : rien à y tenir. L'empêchement dure autant que la connexion qui l'a
/// demandé : il part avec Admin, même arrêté d'un coup.
#[cfg(target_os = "linux")]
mod power_management {
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::Duration;

    use zbus::blocking::Connection;

    const SERVICE: &str = "org.freedesktop.PowerManagement";
    const PATH: &str = "/org/freedesktop/PowerManagement/Inhibit";
    const INTERFACE: &str = "org.freedesktop.PowerManagement.Inhibit";
    /// Le gestionnaire d'énergie redémarre (mise à jour du bureau, plantage)
    /// et oublie ce qu'on lui a demandé : revu à ce rythme.
    const CHECK_EVERY: Duration = Duration::from_secs(30);

    static HELD: Mutex<Option<Sender<()>>> = Mutex::new(None);

    pub fn hold(on: bool) {
        let mut held = HELD.lock().unwrap();
        if on == held.is_some() {
            return;
        }
        // L'ancien fil voit son canal fermé, et rend la veille.
        *held = on.then(|| {
            let (tx, rx) = channel();
            // Un fil à part : un bureau qui ne répond pas ne retient pas Admin.
            std::thread::spawn(move || match Connection::session() {
                Ok(bus) => keep(&bus, &rx, CHECK_EVERY),
                Err(e) => tracing::debug!("éveil : pas de bus de session ({e})"),
            });
            tx
        });
    }

    /// Qui tient le service en ce moment ; `None` : personne (GNOME).
    fn owner(bus: &Connection) -> Option<String> {
        let reply = bus.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "GetNameOwner", &(SERVICE,)).ok()?;
        reply.body().deserialize::<String>().ok()
    }

    /// Tient l'empêchement jusqu'à la fermeture du canal.
    pub fn keep(bus: &Connection, until: &Receiver<()>, every: Duration) {
        let why = crate::i18n::Msg::new("awake.why").text();
        // Le service à qui on l'a demandé, et ce qu'il faut pour le rendre.
        let mut held: Option<(String, u32)> = None;
        loop {
            let now = owner(bus);
            if held.as_ref().map(|(o, _)| o) != now.as_ref() {
                held = now.and_then(|owner| {
                    let asked = bus.call_method(Some(owner.as_str()), PATH, Some(INTERFACE), "Inhibit", &("KyberNow", why.as_str()));
                    match asked.and_then(|r| r.body().deserialize::<u32>()) {
                        Ok(cookie) => {
                            tracing::info!("veille automatique du bureau empêchée");
                            Some((owner, cookie))
                        }
                        Err(e) => {
                            tracing::debug!("éveil : {SERVICE} : {e}");
                            None
                        }
                    }
                });
            }
            match until.recv_timeout(every) {
                Err(RecvTimeoutError::Timeout) => {}
                _ => break,
            }
        }
        if let Some((owner, cookie)) = held {
            let _ = bus.call_method(Some(owner.as_str()), PATH, Some(INTERFACE), "UnInhibit", &(cookie,));
        }
    }

    #[cfg(test)]
    mod tests {
        use std::process::{Child, Command, Stdio};
        use std::sync::Arc;

        use super::*;

        /// Le gestionnaire d'énergie d'un bureau : ce qu'on lui a demandé.
        struct Desktop(Arc<Mutex<Vec<String>>>);

        #[zbus::interface(name = "org.freedesktop.PowerManagement.Inhibit")]
        impl Desktop {
            fn inhibit(&self, app: &str, reason: &str) -> u32 {
                assert!(!reason.is_empty());
                self.0.lock().unwrap().push(format!("+{app}"));
                7
            }
            fn un_inhibit(&self, cookie: u32) {
                self.0.lock().unwrap().push(format!("-{cookie}"));
            }
        }

        struct Bus(Child, String);

        impl Drop for Bus {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        /// Un bus à part, jamais celui de la session.
        fn bus() -> Option<Bus> {
            use std::io::BufRead;
            let mut child = Command::new("dbus-daemon").args(["--session", "--nofork", "--print-address"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
            let mut line = String::new();
            std::io::BufReader::new(child.stdout.take()?).read_line(&mut line).ok()?;
            Some(Bus(child, line.trim().to_string()))
        }

        fn connect(bus: &Bus) -> Connection {
            zbus::blocking::connection::Builder::address(bus.1.as_str()).unwrap().build().unwrap()
        }

        fn wait_for(log: &Mutex<Vec<String>>, want: &[&str]) {
            for _ in 0..100 {
                if *log.lock().unwrap() == want {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("{:?} au lieu de {want:?}", log.lock().unwrap());
        }

        #[test]
        fn demande_redemande_apres_un_redemarrage_et_rendu() {
            let Some(bus) = bus() else { return eprintln!("dbus-daemon absent : essai passé") };
            let log = Arc::new(Mutex::new(Vec::new()));
            let desktop = || {
                let c = connect(&bus);
                c.object_server().at(PATH, Desktop(log.clone())).unwrap();
                c.request_name(SERVICE).unwrap();
                c
            };
            let (tx, rx) = channel::<()>();
            let client = connect(&bus);
            // Le bureau arrive après nous.
            let keeper = std::thread::spawn(move || keep(&client, &rx, Duration::from_millis(50)));
            std::thread::sleep(Duration::from_millis(200));
            let first = desktop();
            wait_for(&log, &["+KyberNow"]);
            std::thread::sleep(Duration::from_millis(300));
            wait_for(&log, &["+KyberNow"]);
            first.close().unwrap();
            let _second = desktop();
            wait_for(&log, &["+KyberNow", "+KyberNow"]);
            drop(tx);
            keeper.join().unwrap();
            wait_for(&log, &["+KyberNow", "+KyberNow", "-7"]);
        }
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
    fn selon_la_session_le_reglage_et_le_pret() {
        let s = state();
        let set = |stay: bool, lend: bool| {
            let mut settings = s.settings.lock().unwrap();
            (settings.power.stay_awake, settings.lend.enabled) = (stay, lend);
        };
        assert_eq!(wanted(&s), Hold::Nothing, "personne");
        let ipad = DeviceInfo { id: "ipad".into(), name: "iPad".into(), kind: None, os: None, app: None };
        s.activity.begin(Some(ipad), "ipad", None, None);
        assert_eq!(wanted(&s), Hold::Session);
        // Réglage coupé : l'écran reste allumé, sinon l'image se fige.
        set(false, false);
        assert_eq!(wanted(&s), Hold::Screen);
        // Le prêt activé garde l'ordinateur prêt pour un ami, réglage ou non.
        set(false, true);
        assert_eq!(wanted(&s), Hold::Lend);
        set(true, false);
        s.activity.end("ipad", Some("ipad"), None);
        assert_eq!(wanted(&s), Hold::Nothing, "session finie");
        let _ = std::fs::remove_dir_all(&s.data_dir);
    }

    /// Pendant une session, la personne peut toujours mettre l'ordinateur en
    /// veille et fermer son rabat ; pendant un prêt, non.
    #[test]
    fn la_veille_demandee_reste_possible_pendant_une_session() {
        let args = |c: Vec<Command>| c.iter().flat_map(|c| c.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()).collect::<Vec<_>>();
        let has = |a: &[String], x: &str| a.iter().any(|v| v == x);
        let (session, lend) = (args(platform::linux(Hold::Session)), args(platform::linux(Hold::Lend)));
        assert!(has(&session, "--what=idle") && has(&session, "idle"), "{session:?}");
        assert!(!session.iter().any(|a| a.contains("sleep") || a.contains("lid") || a.contains("suspend")), "{session:?}");
        assert!(has(&lend, "--what=sleep:idle:handle-lid-switch") && has(&lend, "idle:suspend"), "{lend:?}");
        assert!(!has(&args(platform::mac(Hold::Session)), "-s") && has(&args(platform::mac(Hold::Lend)), "-s"));
    }

    #[test]
    fn tenu_repris_s_il_meurt_et_rendu() {
        let alive = |pid: u32| unsafe { libc::kill(pid as i32, 0) } == 0;
        let cat = |_| vec![Command::new("cat")];
        let mut held = platform::Held::new();
        held.set(Hold::Session, cat);
        let pid = held.pids()[0];
        held.set(Hold::Session, |_| panic!("déjà tenu"));
        assert!(alive(pid));
        // Le prêt s'active pendant la session : la forme large prend la place.
        held.set(Hold::Lend, cat);
        assert!(!alive(pid) && held.pids().len() == 1);
        let pid = held.pids()[0];
        held.set(Hold::Screen, |_| panic!("rien à tenir ici"));
        assert!(held.pids().is_empty() && !alive(pid));
        // Sorti de lui-même : pas relancé à chaque seconde.
        held.set(Hold::Session, |_| vec![Command::new("true")]);
        std::thread::sleep(Duration::from_millis(300));
        held.set(Hold::Session, |_| panic!("trop tôt"));
        assert!(held.pids().is_empty());
        held.set(Hold::Nothing, cat);
        held.set(Hold::Session, cat);
        assert_eq!(held.pids().len(), 1);
    }
}
