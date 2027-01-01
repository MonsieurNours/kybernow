//! L'image d'attente d'un ordinateur verrouillé.
//!
//! GNOME ferme toutes les captures en se verrouillant, et en refuse de
//! nouvelles jusqu'au déverrouillage. Kyber reçoit à la place un fond uni et
//! un texte (correctif 0108) ; refermer le tube arrête ce flux, et l'app
//! reprend l'image de l'écran revenu.

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Côté du fond envoyé, celui qu'attend le correctif 0108 ; agrandi ensuite.
const SIDE: usize = 16;
const GREY: u8 = 26;
const EVERY: Duration = Duration::from_millis(250);
pub const FRAMERATE: &str = "4/1";

pub struct Curtain {
    path: PathBuf,
    over: Arc<AtomicBool>,
}

impl Curtain {
    pub fn new(path: PathBuf) -> std::io::Result<Self> {
        let _ = std::fs::remove_file(&path);
        let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())?;
        if unsafe { libc::mkfifo(name.as_ptr(), 0o600) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // En lecture aussi : Kyber l'ouvre et le relâche sans que ce bout se ferme.
        let mut pipe = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NONBLOCK).open(&path)?;
        let over = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&over);
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                // Une image d'avance au plus : personne ne lit, rien ne s'accumule.
                let mut waiting: libc::c_int = 0;
                unsafe { libc::ioctl(pipe.as_raw_fd(), libc::FIONREAD, &mut waiting) };
                if waiting == 0 {
                    let _ = pipe.write(&[GREY; SIDE * SIDE]);
                }
                std::thread::sleep(EVERY);
            }
        });
        Ok(Self { path, over })
    }

    /// Kyber en fait le fond et le texte, à la taille de l'écran.
    pub fn source(&self) -> String {
        format!("kybernow-locked:{}:{}", if french() { "fr" } else { "en" }, self.path.display())
    }
}

impl Drop for Curtain {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_file(&self.path);
    }
}

fn french() -> bool {
    let set = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    set("LC_ALL").or_else(|| set("LC_MESSAGES")).or_else(|| set("LANG")).is_some_and(|l| l.starts_with("fr"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn le_tube_se_lit_image_par_image_puis_se_ferme() {
        let path = std::env::temp_dir().join(format!("kn-verrou-{}", std::process::id()));
        let curtain = Curtain::new(path.clone()).unwrap();
        let mut reader = std::fs::File::open(&path).unwrap();
        let mut image = [0; SIDE * SIDE];
        for _ in 0..2 {
            reader.read_exact(&mut image).unwrap();
            assert!(image.iter().all(|p| *p == GREY));
        }
        drop(curtain);
        assert!(!path.exists());
        let mut rest = Vec::new();
        assert!(reader.read_to_end(&mut rest).is_ok(), "fermé, pas bloqué");
    }
}
