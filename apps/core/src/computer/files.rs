//! Les fichiers de l'ordinateur, pour un appareil de confiance : l'icône d'une
//! app, et une vidéo de « Dernières vidéos » (docs/droits.md, « Routes »).

use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{SettingsError, invalid};
use crate::console::{Answer, Console, ConsoleError};
use crate::relay::RelayError;

/// Une icône est petite ; au-delà, ce n'en est pas une.
const MAX_ICON: u64 = 4 * 1024 * 1024;
/// Une vidéo vient par morceaux : un réseau qui se coupe ne fait refaire que
/// le dernier, et un jeton d'accès échu se renouvelle en route.
#[cfg(not(test))]
const PIECE: u64 = 4 * 1024 * 1024;
#[cfg(test)]
const PIECE: u64 = 4;
const PIECE_WITHIN: Duration = Duration::from_secs(120);
/// Un réseau coupé, un ordinateur qui se rattache au relais : les attentes avant
/// chaque nouvel essai du même morceau, une minute et demie en tout.
#[cfg(not(test))]
const WAITS: [Duration; 7] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(6),
    Duration::from_secs(12),
    Duration::from_secs(20),
    Duration::from_secs(25),
    Duration::from_secs(25),
];
#[cfg(test)]
const WAITS: [Duration; 7] = [Duration::from_millis(1); 7];
/// Ce qui est relu de la fin d'un fichier gardé, avant de le continuer.
#[cfg(not(test))]
const OVERLAP: u64 = 256 * 1024;
#[cfg(test)]
const OVERLAP: u64 = 2;

/// Fin d'un téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Download {
    Done,
    /// Arrêté par l'app : rien n'est gardé.
    Stopped,
}

/// Une coupure, qui peut passer ; le reste est une réponse, et ne se redemande pas.
fn cut(e: &SettingsError) -> bool {
    matches!(
        e,
        SettingsError::Other(ConsoleError::Network(_) | ConsoleError::Relay(RelayError::Unreachable(_) | RelayError::StationOffline | RelayError::Refused(_) | RelayError::TooMany { .. }))
    )
}

/// Ce qui est déjà reçu, à côté du fichier voulu. Sa taille attendue est dans son nom.
struct Part {
    path: PathBuf,
    file: File,
    got: u64,
    total: u64,
}

impl Part {
    fn path(to: &Path, total: u64) -> PathBuf {
        to.with_file_name(format!("{}.{total}.partie", to.file_name().unwrap_or_default().to_string_lossy()))
    }

    /// Celui d'un appel d'avant, s'il en reste un lisible.
    fn find(to: &Path) -> Option<Part> {
        let start = format!("{}.", to.file_name()?.to_string_lossy());
        std::fs::read_dir(to.parent()?).ok()?.flatten().find_map(|f| {
            let total: u64 = f.file_name().to_string_lossy().strip_prefix(&start)?.strip_suffix(".partie")?.parse().ok()?;
            let mut file = OpenOptions::new().read(true).write(true).open(f.path()).ok()?;
            let got = file.seek(SeekFrom::End(0)).ok().filter(|got| (1..=total).contains(got))?;
            Some(Part { path: f.path(), file, got, total })
        })
    }

    fn create(to: &Path, total: u64) -> std::io::Result<Part> {
        let path = Part::path(to, total);
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path)?;
        Ok(Part { path, file, got: 0, total })
    }

    /// `piece`, relu à partir de `from`, redit-il la fin de ce fichier ?
    fn continues(&mut self, from: u64, piece: &[u8]) -> std::io::Result<bool> {
        let mut kept = vec![0; (self.got - from) as usize];
        self.file.seek(SeekFrom::Start(from))?;
        self.file.read_exact(&mut kept)?;
        Ok(piece.starts_with(&kept))
    }
}

/// Un nom de fichier dans une adresse.
fn encoded(name: &str) -> String {
    name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// `bytes 0-3/10` : le premier octet, et la taille du fichier entier.
fn content_range(text: &str) -> Option<(u64, u64)> {
    let (range, total) = text.strip_prefix("bytes ")?.split_once('/')?;
    Some((range.split_once('-')?.0.parse().ok()?, total.parse().ok()?))
}

impl Console {
    /// L'icône (PNG) d'une app du catalogue : `name`, le champ `icon` de
    /// `GET /api/computer/apps`.
    pub fn app_icon(&self, name: &str) -> Result<Vec<u8>, SettingsError> {
        self.retry_on_refused_token(|| {
            let resp = self.file(&format!("apps/icon/{}", encoded(name)), None, Duration::from_secs(8))?;
            let mut out = Vec::new();
            resp.into_reader().take(MAX_ICON).read_to_end(&mut out).map_err(network)?;
            Ok(out)
        })
    }

    /// Télécharge une vidéo : `name`, le champ `name` de `files` dans
    /// `GET /api/computer/recordings` ; `to`, le fichier à écrire, qui
    /// n'apparaît qu'entier. `progress(reçu, total)` rend faux pour arrêter (rien
    /// n'est gardé) ; il est aussi appelé pendant l'attente d'un réseau coupé,
    /// `total` à 0 tant qu'on ne le connaît pas. Bloque tout le temps du transfert.
    ///
    /// Une coupure fait refaire le même morceau pendant une à deux minutes. Au-delà,
    /// l'appel échoue, mais ce qui est reçu reste à côté de `to`
    /// (`<nom>.<taille>.partie`) : le même appel, plus tard, reprend là.
    pub fn download_recording(&self, name: &str, to: &Path, mut progress: impl FnMut(u64, u64) -> bool) -> Result<Download, SettingsError> {
        let path = format!("recordings/files/{}", encoded(name));
        let mut part = Part::find(to);
        let r = self.pieces(&path, to, &mut part, &mut progress);
        match (r, part) {
            (Ok(Download::Done), Some(p)) => {
                let kept = p.path.clone();
                p.file.sync_all().and_then(|()| std::fs::rename(&kept, to)).map(|()| Download::Done).map_err(|e| {
                    let _ = std::fs::remove_file(&kept);
                    disk(e)
                })
            }
            // Le réseau n'est pas revenu : la suite, au prochain appel.
            (Err(e), _) if cut(&e) => Err(e),
            (r, p) => {
                if let Some(p) = p {
                    let _ = std::fs::remove_file(p.path);
                }
                r
            }
        }
    }

    fn pieces(&self, path: &str, to: &Path, part: &mut Option<Part>, progress: &mut impl FnMut(u64, u64) -> bool) -> Result<Download, SettingsError> {
        // Repris d'un appel d'avant : la fin de ce qui est gardé doit être celle
        // de la vidéo d'aujourd'hui, sinon tout recommence.
        if let Some(p) = part {
            let from = p.got.saturating_sub(OVERLAP);
            let Some((piece, size)) = self.piece_again(path, from, p.got, p.total, progress)? else { return Ok(Download::Stopped) };
            if size != p.total || !p.continues(from, &piece).map_err(disk)? {
                let _ = std::fs::remove_file(&p.path);
                *part = None;
            } else if !progress(p.got, size) {
                return Ok(Download::Stopped);
            }
        }
        loop {
            let (got, total) = part.as_ref().map_or((0, 0), |p| (p.got, p.total));
            if part.is_some() && got >= total {
                return Ok(Download::Done);
            }
            let Some((piece, size)) = self.piece_again(path, got, got, total, progress)? else { return Ok(Download::Stopped) };
            // Effacée puis remplacée, ou encore en cours d'enregistrement : pas deux moitiés différentes.
            if (part.is_some() && total != size) || (piece.is_empty() && got < size) {
                return Err(invalid("computer.video_changed"));
            }
            if part.is_none() {
                *part = Some(Part::create(to, size).map_err(disk)?);
            }
            let p = part.as_mut().expect("créé juste avant");
            p.file.write_all(&piece).map_err(disk)?;
            p.got += piece.len() as u64;
            if !progress(p.got, size) {
                return Ok(Download::Stopped);
            }
        }
    }

    /// Un morceau, redemandé tant que le réseau est coupé ([`WAITS`]) ; `None` :
    /// arrêté par l'app pendant l'attente. `got`, `total` : pour `progress`.
    fn piece_again(&self, path: &str, from: u64, got: u64, total: u64, progress: &mut impl FnMut(u64, u64) -> bool) -> Result<Option<(Vec<u8>, u64)>, SettingsError> {
        let mut waits = WAITS.iter();
        loop {
            let e = match self.retry_on_refused_token(|| self.piece(path, from)) {
                Err(e) if cut(&e) => e,
                r => return r.map(Some),
            };
            let Some(wait) = waits.next() else { return Err(e) };
            log::info!("vidéo : coupure à {from}, nouvel essai dans {} s ({e})", wait.as_secs());
            let until = Instant::now() + *wait;
            while Instant::now() < until {
                if !progress(got, total) {
                    return Ok(None);
                }
                std::thread::sleep(until.saturating_duration_since(Instant::now()).min(Duration::from_millis(500)));
            }
        }
    }

    /// Les octets à partir de `from`, et la taille du fichier.
    fn piece(&self, path: &str, from: u64) -> Result<(Vec<u8>, u64), SettingsError> {
        let resp = self.file(path, Some((from, from + PIECE - 1)), PIECE_WITHIN)?;
        let whole = resp.header("content-length").and_then(|l| l.parse().ok()).unwrap_or(0);
        let size = match (resp.status(), resp.header("content-range").and_then(content_range)) {
            (206, Some((start, total))) if start == from => total,
            // Un fichier vide : la réponse entière, sans rien.
            (200, _) if from == 0 && whole == 0 => 0,
            _ => return Err(SettingsError::StationTooOld),
        };
        let mut out = Vec::new();
        resp.into_reader().take(PIECE).read_to_end(&mut out).map_err(network)?;
        if (out.len() as u64) < PIECE.min(size - from.min(size)) {
            return Err(network(std::io::ErrorKind::UnexpectedEof.into()));
        }
        Ok((out, size))
    }

    fn file(&self, path: &str, range: Option<(u64, u64)>, within: Duration) -> Result<ureq::Response, SettingsError> {
        let mut request = self.request("GET", &format!("api/computer/{path}"), within);
        if let Some((a, b)) = range {
            request = request.set("Range", &format!("bytes={a}-{b}"));
        }
        match request.call() {
            r @ Err(ureq::Error::Status(401, _)) => Err(SettingsError::Other(self.failure(r.unwrap_err()))),
            r => match self.answer(r).map_err(SettingsError::Other)? {
                // La page d'Admin (200, HTML) d'une Station qui ne connaît pas la route.
                Answer::Ok(r) if r.content_type() == "text/html" => Err(SettingsError::StationTooOld),
                Answer::Ok(r) => Ok(r),
                // Plus là : la route, elle, existe (une Station d'avant les rôles n'ouvre pas cette rubrique).
                Answer::Refused(r) if r.status == 404 && r.body.get("code").is_none() => Err(invalid("computer.file_gone")),
                Answer::Refused(r) => Err(SettingsError::from_reply(r.status, r.body, r.retry_after)),
            },
        }
    }
}

fn network(e: std::io::Error) -> SettingsError {
    SettingsError::Other(ConsoleError::Network(e.to_string()))
}

/// Le disque de cet appareil (plein, dossier refusé).
fn disk(e: std::io::Error) -> SettingsError {
    SettingsError::Invalid { message: e.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::tests::fake_admin_pinned;

    fn place() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kn-video-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn console(answers: Vec<(u16, &'static str, &'static str)>) -> (Console, std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>) {
        let (port, seen, fp) = fake_admin_pinned(answers);
        (Console::new("127.0.0.1", port, "mac", "secret", Some(fp)), seen)
    }

    #[test]
    fn une_video_par_morceaux() {
        let dir = place();
        let to = dir.join("Partie.mp4");
        let (c, seen) = console(vec![
            (206, "Content-Range: bytes 0-3/10\r\n", "0123"),
            // Coupé en route : le même morceau, encore.
            (206, "Content-Range: bytes 4-7/10\r\n", "45"),
            (206, "Content-Range: bytes 4-7/10\r\n", "4567"),
            (206, "Content-Range: bytes 8-9/10\r\n", "89"),
        ]);
        let mut steps = Vec::new();
        let r = c.download_recording("Séance 1.mp4", &to, |got, total| {
            assert!(!to.exists(), "le fichier n'apparaît qu'entier");
            steps.push((got, total));
            true
        });
        // Redit pendant l'attente du morceau coupé.
        steps.dedup();
        assert_eq!((r.unwrap(), steps), (Download::Done, vec![(4, 10), (8, 10), (10, 10)]));
        assert_eq!(std::fs::read(&to).unwrap(), b"0123456789");
        assert!(seen.lock().unwrap()[0].0.starts_with("GET /api/computer/recordings/files/S%C3%A9ance%201.mp4 "));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "rien d'autre ne reste");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Une vraie coupure : l'ordinateur ne répond plus à plusieurs essais de
    /// suite, puis revient. Trop longue, ce qui est reçu reste, et l'appel suivant
    /// reprend là.
    #[test]
    fn une_vraie_coupure() {
        const CUT: (u16, &str, &str) = (0, "", "");
        let dir = place();
        let to = dir.join("v.mp4");
        let first = (206, "Content-Range: bytes 0-3/6\r\n", "0123");
        let last = (206, "Content-Range: bytes 4-5/6\r\n", "45");
        let (c, seen) = console(vec![first, CUT, CUT, CUT, CUT, CUT, last]);
        assert_eq!(c.download_recording("v.mp4", &to, |_, _| true).unwrap(), Download::Done);
        assert_eq!((std::fs::read(&to).unwrap().as_slice(), seen.lock().unwrap().len()), (&b"012345"[..], 7));
        std::fs::remove_file(&to).unwrap();
        // L'app peut arrêter pendant l'attente : rien ne reste.
        let (c, _) = console(vec![first, CUT]);
        let mut calls = 0;
        let r = c.download_recording("v.mp4", &to, |_, _| {
            calls += 1;
            calls < 2
        });
        assert_eq!((r.unwrap(), std::fs::read_dir(&dir).unwrap().count()), (Download::Stopped, 0));
        // Il ne revient pas : l'appel échoue, et garde les quatre octets.
        let (c, _) = console(vec![first]);
        assert_eq!(c.download_recording("v.mp4", &to, |_, _| true).unwrap_err().kind(), "other");
        assert_eq!(std::fs::read(dir.join("v.mp4.6.partie")).unwrap(), b"0123");
        // Plus tard : la fin gardée est relue, puis la suite.
        let (c, seen) = console(vec![(206, "Content-Range: bytes 2-5/6\r\n", "2345"), last]);
        let mut steps = Vec::new();
        assert_eq!(c.download_recording("v.mp4", &to, |got, _| { steps.push(got); true }).unwrap(), Download::Done);
        assert_eq!((std::fs::read(&to).unwrap().as_slice(), steps, seen.lock().unwrap().len()), (&b"012345"[..], vec![4, 6], 2));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // Une autre vidéo sous le même nom : tout recommence.
        std::fs::remove_file(&to).unwrap();
        std::fs::write(dir.join("v.mp4.6.partie"), b"0123").unwrap();
        let (c, _) = console(vec![(206, "Content-Range: bytes 2-5/6\r\n", "cdef"), (206, "Content-Range: bytes 0-3/6\r\n", "abcd"), (206, "Content-Range: bytes 4-5/6\r\n", "ef")]);
        assert_eq!(c.download_recording("v.mp4", &to, |_, _| true).unwrap(), Download::Done);
        assert_eq!(std::fs::read(&to).unwrap(), b"abcdef");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Par le relais aussi, une coupure se retente ; un refus, jamais.
    #[test]
    fn ce_qui_se_retente() {
        let relay = |e| SettingsError::Other(ConsoleError::Relay(e));
        for e in [relay(RelayError::StationOffline), relay(RelayError::Unreachable("x".into())), relay(RelayError::TooMany { seconds: None }), SettingsError::Other(ConsoleError::Network("x".into()))] {
            assert!(cut(&e), "{e}");
        }
        for e in [relay(RelayError::AccessOff), relay(RelayError::ApprovalDenied("x".into())), SettingsError::Other(ConsoleError::Http { status: 401, message: "x".into() }), SettingsError::StationTooOld] {
            assert!(!cut(&e), "{e}");
        }
    }

    #[test]
    fn arretee_changee_ou_disparue_rien_ne_reste() {
        let dir = place();
        let to = dir.join("v.mp4");
        let first = (206, "Content-Range: bytes 0-3/10\r\n", "0123");
        let (c, _) = console(vec![first]);
        assert_eq!(c.download_recording("v.mp4", &to, |_, _| false).unwrap(), Download::Stopped);
        let (c, _) = console(vec![first, (206, "Content-Range: bytes 4-7/12\r\n", "4567")]);
        assert_eq!(c.download_recording("v.mp4", &to, |_, _| true).unwrap_err().kind(), "invalid");
        let (c, _) = console(vec![(404, "", "")]);
        let e = c.download_recording("v.mp4", &to, |_, _| true).unwrap_err();
        assert!(e.kind() == "invalid" && !e.text(crate::i18n::Lang::Fr).starts_with("computer."), "{e}");
        let (c, _) = console(vec![(403, "", r#"{"error":"non","code":"not_trusted"}"#)]);
        assert!(c.download_recording("v.mp4", &to, |_, _| true).unwrap_err().is_access());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
