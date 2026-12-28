//! Les fichiers de l'ordinateur, pour un appareil de confiance : l'icône d'une
//! app, et une vidéo de « Dernières vidéos » (docs/droits.md, « Routes »).

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use super::{SettingsError, invalid};
use crate::console::{Answer, Console, ConsoleError};

/// Une icône est petite ; au-delà, ce n'en est pas une.
const MAX_ICON: u64 = 4 * 1024 * 1024;
/// Une vidéo vient par morceaux : un réseau qui se coupe ne fait refaire que
/// le dernier, et un jeton d'accès échu se renouvelle en route.
#[cfg(not(test))]
const PIECE: u64 = 4 * 1024 * 1024;
#[cfg(test)]
const PIECE: u64 = 4;
const PIECE_WITHIN: Duration = Duration::from_secs(120);
const PIECE_TRIES: u32 = 3;

/// Fin d'un téléchargement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Download {
    Done,
    /// Arrêté par l'app : rien n'est gardé.
    Stopped,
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
    /// n'apparaît qu'entier. `progress(reçu, total)` rend faux pour arrêter.
    /// Bloque tout le temps du transfert.
    pub fn download_recording(&self, name: &str, to: &Path, mut progress: impl FnMut(u64, u64) -> bool) -> Result<Download, SettingsError> {
        let path = format!("recordings/files/{}", encoded(name));
        let part = to.with_file_name(format!("{}.partie", to.file_name().unwrap_or_default().to_string_lossy()));
        let r = File::create(&part).map_err(disk).and_then(|mut file| {
            let done = self.pieces(&path, &mut file, &mut progress)?;
            file.sync_all().map_err(disk)?;
            Ok(done)
        });
        match r {
            Ok(Download::Done) => std::fs::rename(&part, to).map(|()| Download::Done).map_err(|e| {
                let _ = std::fs::remove_file(&part);
                disk(e)
            }),
            other => {
                let _ = std::fs::remove_file(&part);
                other
            }
        }
    }

    fn pieces(&self, path: &str, file: &mut File, progress: &mut impl FnMut(u64, u64) -> bool) -> Result<Download, SettingsError> {
        let (mut got, mut total) = (0u64, None);
        while total.is_none_or(|t| got < t) {
            let mut tries = 0;
            let (piece, size) = loop {
                tries += 1;
                match self.retry_on_refused_token(|| self.piece(path, got)) {
                    // Le réseau s'est coupé : le même morceau, encore.
                    Err(SettingsError::Other(ConsoleError::Network(e))) if tries < PIECE_TRIES => log::info!("vidéo : morceau à {got} refait ({e})"),
                    r => break r?,
                }
            };
            // Effacée puis remplacée, ou encore en cours d'enregistrement : pas deux moitiés différentes.
            if total.is_some_and(|t| t != size) || (piece.is_empty() && got < size) {
                return Err(invalid("computer.video_changed"));
            }
            file.write_all(&piece).map_err(disk)?;
            got += piece.len() as u64;
            total = Some(size);
            if !progress(got, size) {
                return Ok(Download::Stopped);
            }
        }
        Ok(Download::Done)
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
        assert_eq!((r.unwrap(), steps), (Download::Done, vec![(4, 10), (8, 10), (10, 10)]));
        assert_eq!(std::fs::read(&to).unwrap(), b"0123456789");
        assert!(seen.lock().unwrap()[0].0.starts_with("GET /api/computer/recordings/files/S%C3%A9ance%201.mp4 "));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "rien d'autre ne reste");
        std::fs::remove_dir_all(dir).unwrap();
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
