//! Un seul installateur à la fois : deux copies qui écrivent dans le même
//! dossier laisseraient une Station mêlée. Le premier garde un verrou nommé
//! jusqu'à sa sortie, installation, réparation et désinstallation comprises.

use std::time::{Duration, Instant};

/// Un installateur qui vient de se fermer efface encore ses fichiers de
/// passage (`bin/setup.rs`, `window`) : on lui laisse ce temps.
const PATIENCE: Duration = Duration::from_secs(8);

/// Le verrou ; Windows le reprend à la fin du programme, même tué.
pub struct Alone(#[allow(dead_code)] sys::Lock);

/// Prend le verrou, ou `None` si un autre installateur travaille. `shown` est
/// appelé à chaque essai : vrai si sa fenêtre est passée devant, et l'attente
/// s'arrête là.
pub fn alone(shown: impl Fn() -> bool) -> Option<Alone> {
    take(sys::LOCK, PATIENCE, shown)
}

fn take(name: &str, patience: Duration, shown: impl Fn() -> bool) -> Option<Alone> {
    let start = Instant::now();
    loop {
        if let Some(lock) = sys::lock(name) {
            return Some(Alone(lock));
        }
        if shown() || start.elapsed() >= patience {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Met devant la fenêtre de l'installateur déjà ouvert, trouvée à son titre.
pub fn show(titles: &[String]) -> bool {
    titles.iter().any(|title| sys::show(title))
}

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};

    /// `Global` : deux comptes ouverts sur le même ordinateur comptent aussi.
    pub const LOCK: &str = r"Global\KyberNow-Station-Setup";

    pub struct Lock(HANDLE);

    impl Drop for Lock {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn lock(name: &str) -> Option<Lock> {
        unsafe {
            let handle = CreateMutexW(std::ptr::null(), 0, wide(name).as_ptr());
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            if handle.is_null() {
                return None;
            }
            let lock = Lock(handle);
            (!exists).then_some(lock)
        }
    }

    pub fn show(title: &str) -> bool {
        unsafe {
            let window = FindWindowW(std::ptr::null(), wide(title).as_ptr());
            if window.is_null() {
                return false;
            }
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
            true
        }
    }
}

/// Ailleurs que sous Windows, ce lanceur ne sert qu'aux essais.
#[cfg(not(windows))]
mod sys {
    use std::collections::HashSet;
    use std::sync::Mutex;

    pub const LOCK: &str = "KyberNow-Station-Setup";
    static HELD: Mutex<Option<HashSet<String>>> = Mutex::new(None);

    pub struct Lock(String);

    impl Drop for Lock {
        fn drop(&mut self) {
            HELD.lock().unwrap().get_or_insert_default().remove(&self.0);
        }
    }

    pub fn lock(name: &str) -> Option<Lock> {
        HELD.lock().unwrap().get_or_insert_default().insert(name.to_string()).then(|| Lock(name.to_string()))
    }

    pub fn show(_title: &str) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_seul_installateur_a_la_fois() {
        let name = format!("{}-essai-{}", sys::LOCK, std::process::id());
        let short = Duration::from_millis(300);
        let first = take(&name, short, || false).expect("le premier passe");
        assert!(take(&name, short, || false).is_none(), "le second attend, puis renonce");
        // Sa fenêtre est passée devant : pas d'attente.
        let start = Instant::now();
        assert!(take(&name, Duration::from_secs(30), || true).is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
        // Le premier se ferme pendant l'attente : le suivant prend sa place.
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        assert!(take(&name, Duration::from_secs(10), || false).is_some());
        closing.join().unwrap();
    }
}
