//! L'attente du fil qui rend le son à l'heure : jusqu'à un instant, ou jusqu'à
//! ce qu'on le réveille. À la milliseconde près, sinon le son ralentit : sous
//! Windows, une attente ordinaire ne se réveille que toutes les 15 ms, et une
//! carte son rend ses blocs toutes les 10.

use std::time::Instant;

#[cfg(not(windows))]
pub(crate) struct Alarm(std::sync::Mutex<bool>, std::sync::Condvar);

#[cfg(not(windows))]
impl Alarm {
    pub(crate) fn new() -> Self {
        Self(std::sync::Mutex::new(false), std::sync::Condvar::new())
    }

    pub(crate) fn ring(&self) {
        *self.0.lock().unwrap() = true;
        self.1.notify_all();
    }

    pub(crate) fn wait(&self, until: Option<Instant>) {
        let mut rung = self.0.lock().unwrap();
        while !*rung {
            rung = match until.map(|at| at.saturating_duration_since(Instant::now())) {
                None => self.1.wait(rung).unwrap(),
                Some(left) if left.is_zero() => break,
                Some(left) => self.1.wait_timeout(rung, left).unwrap().0,
            };
        }
        *rung = false;
    }

    /// Ce fil ne doit pas attendre son tour.
    pub(crate) fn hurry() {}
}

#[cfg(windows)]
pub(crate) struct Alarm {
    bell: windows_sys::Win32::Foundation::HANDLE,
    timer: windows_sys::Win32::Foundation::HANDLE,
}

// SAFETY: deux objets d'attente de Windows, faits pour servir à plusieurs fils.
#[cfg(windows)]
unsafe impl Send for Alarm {}
#[cfg(windows)]
unsafe impl Sync for Alarm {}

#[cfg(windows)]
impl Alarm {
    pub(crate) fn new() -> Self {
        use std::ptr::null;
        use windows_sys::Win32::System::Threading::*;
        // SAFETY: objets sans nom ; la minuterie précise existe depuis Windows
        // 10 1803, l'ordinaire la remplace.
        unsafe {
            let mut timer = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
            if timer.is_null() {
                timer = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS);
            }
            Self { bell: CreateEventW(null(), 0, 0, null()), timer }
        }
    }

    pub(crate) fn ring(&self) {
        // SAFETY: événement tenu par `self`.
        unsafe { windows_sys::Win32::System::Threading::SetEvent(self.bell) };
    }

    pub(crate) fn wait(&self, until: Option<Instant>) {
        use windows_sys::Win32::System::Threading::*;
        let mut count = 1;
        if let Some(at) = until {
            // En dixièmes de microseconde, négatif : à partir de maintenant.
            let left = -(at.saturating_duration_since(Instant::now()).as_nanos() as i64 / 100).max(1);
            // SAFETY: minuterie tenue par `self`, échéance vivante pendant l'appel.
            if unsafe { SetWaitableTimer(self.timer, &left, 0, None, std::ptr::null(), 0) } != 0 {
                count = 2;
            }
        }
        let both = [self.bell, self.timer];
        // SAFETY: deux objets tenus par `self`.
        unsafe { WaitForMultipleObjects(count, both.as_ptr(), 0, if until.is_some() && count == 1 { 1 } else { INFINITE }) };
    }

    /// Ce fil ne doit pas attendre son tour.
    pub(crate) fn hurry() {
        use windows_sys::Win32::System::Threading::*;
        // SAFETY: le fil courant.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
    }
}

#[cfg(windows)]
impl Drop for Alarm {
    fn drop(&mut self) {
        // SAFETY: objets ouverts par nous.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.bell);
            windows_sys::Win32::Foundation::CloseHandle(self.timer);
        }
    }
}
