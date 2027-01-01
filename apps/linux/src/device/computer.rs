//! Les réglages de l'ordinateur, demandés à sa Station (`kybernow_ui::computer_core`) ; ici, le chemin vers elle, et une vidéo
//! rangée dans Téléchargements.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use kybernow_core::computer::Download;
use kybernow_core::console::Console;
pub use kybernow_ui::computer_core::rights;

use super::Event;
use super::accounts::{admin, console_of, lang};
use crate::computer::{Ask, Reply};
use crate::model::Host;

/// `away` : l'ordinateur n'est joignable que par le relais.
pub fn ask(host: Host, away: bool, ask: Ask, tx: Sender<Event>) {
    kybernow_ui::computer_core::queue(&ask.clone(), move || {
        let c = if away { admin(&host, true) } else { console_of(&host) };
        let say = |reply: Reply| { let _ = tx.send(Event::Computer { host: host.id.clone(), reply }); };
        match ask {
            Ask::Download { name, play } => say(download(&c, name, play, &say)),
            ask => kybernow_ui::computer_core::ask(&c, away, ask, &say),
        }
    });
}

/// Une vidéo dans Téléchargements, sous un nom libre.
fn download(c: &Console, name: String, play: bool, say: &dyn Fn(Reply)) -> Reply {
    use crate::computer::{holds_video, not_a_video, video_name};
    if !video_name(&name) { return Reply::NotDownloaded { text: not_a_video().into(), name } }
    let Some(dir) = crate::journal::downloads_dir().filter(|d| std::fs::create_dir_all(d).is_ok()) else {
        return Reply::NotDownloaded { text: crate::i18n::tr("Le dossier Téléchargements n'est pas accessible.", "The Downloads folder can't be reached.").into(), name };
    };
    let to = free(dir.join(&name));
    let mut told = 0;
    let r = c.download_recording(&name, &to, |got, total| {
        let percent = if total > 0 { got * 100 / total } else { 0 };
        if percent != told || total == 0 {
            told = percent;
            say(Reply::Downloading { name: name.clone(), part: (total > 0).then_some(percent as f32 / 100.0) });
        }
        true
    });
    match r {
        Ok(Download::Done) if !holds_video(&to) => {
            let _ = std::fs::remove_file(&to);
            Reply::NotDownloaded { name, text: not_a_video().into() }
        }
        Ok(Download::Done) => Reply::Downloaded { name, path: to.display().to_string(), play },
        Ok(_) => Reply::NotDownloaded { name, text: String::new() },
        Err(e) => Reply::NotDownloaded { name, text: e.text(lang()) },
    }
}

/// Le premier nom libre : « partie.mp4 », puis « partie 2.mp4 ». Le nom est déjà contrôlé (`video_name`).
fn free(p: PathBuf) -> PathBuf {
    if !p.exists() { return p }
    let part = |x: Option<&std::ffi::OsStr>| x.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ext) = (part(p.file_stem()), part(p.extension()));
    (2..).map(|i| p.with_file_name(if ext.is_empty() { format!("{stem} {i}") } else { format!("{stem} {i}.{ext}") })).find(|p| !p.exists()).unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nom_deja_pris_prend_un_numero() {
        let dir = std::env::temp_dir().join(format!("kybernow-videos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("partie.mp4");
        assert_eq!(free(p.clone()), p);
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(free(p), dir.join("partie 2.mp4"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
