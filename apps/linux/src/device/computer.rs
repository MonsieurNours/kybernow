//! Les réglages de l'ordinateur, demandés à sa Station (`/api/computer`, docs/droits.md). Lectures et changements passent l'un
//! après l'autre, hors du fil de l'interface : une réponse ne double pas la suivante. Ce qui dure (essayer un écran, une vidéo)
//! a son propre fil. Ce que l'on en fait : `crate::computer`.

use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use kybernow_core::computer::{Download, SettingsError};
use kybernow_core::console::{Console, Info};
use serde_json::json;

use super::Event;
use super::accounts::{admin, console_of, lang};
use crate::computer::{Ask, Reply, Rights, extra};
use crate::model::Host;

/// Ce que cet appareil peut régler, d'après la réponse de la Station.
pub fn rights(info: &Info) -> Rights {
    let a = info.settings_access();
    Rights { kind: a.kind().into(), text: a.text(lang()), restart: info.can_restart(), update: info.can_update(), direct: info.direct.as_ref().map(|d| d.allowed() != kybernow_core::direct::Allowed::Off) }
}

/// `away` : l'ordinateur n'est joignable que par le relais.
pub fn ask(host: Host, away: bool, ask: Ask, tx: Sender<Event>) {
    let own = matches!(ask, Ask::TryScreen | Ask::Check | Ask::Download { .. });
    let work = move || {
        let c = if away { admin(&host, true) } else { console_of(&host) };
        let say = |reply: Reply| { let _ = tx.send(Event::Computer { host: host.id.clone(), reply }); };
        match ask {
            Ask::Read { turn, section } => {
                if away {
                    let r = match c.info() {
                        Ok(i) => rights(&i),
                        Err(e) => return say(Reply::Unread(e.to_string())),
                    };
                    let readable = r.readable();
                    say(Reply::Rights(r));
                    if !readable { return }
                }
                say(read(&c, turn, section))
            }
            Ask::Call { method, path, body } => say(match c.computer_call(method, &path, body.as_ref()) {
                Ok(value) => Reply::Done { path, value },
                Err(e) => {
                    log::info!("réglages de l'ordinateur : {method} {path} refusé ({})", e.kind());
                    let again = (e.kind() == "confirm").then(|| (path, body.unwrap_or_else(|| json!({}))));
                    Reply::Refused { text: e.text(lang()), confirm: again }
                }
            }),
            Ask::TryScreen => {
                // La Station répond quand l'essai commence ; il dure 15 s.
                match c.computer_call("POST", "screen/try", None) {
                    Ok(_) => std::thread::sleep(Duration::from_secs(15)),
                    Err(e) => say(refused(e)),
                }
                say(Reply::Rested);
            }
            Ask::Check => {
                if let Err(e) = c.station_check() { log::info!("station : recherche refusée ({e})") }
                say(Reply::Rested);
            }
            Ask::Download { name, play } => say(download(&c, name, play, &say)),
        }
    };
    if own {
        std::thread::Builder::new().name("reglages-long".into()).spawn(work).ok();
        return;
    }
    type Work = Box<dyn FnOnce() + Send>;
    static LINE: OnceLock<Sender<Work>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (tx, rx) = channel::<Work>();
        std::thread::Builder::new().name("reglages".into()).spawn(move || for w in rx { w() }).ok();
        tx
    });
    let _ = line.send(Box::new(work));
}

fn refused(e: SettingsError) -> Reply {
    Reply::Refused { text: e.text(lang()), confirm: None }
}

/// Tous les réglages, puis ce que la rubrique montre en plus. Une liste refusée manque, sans cacher le reste.
fn read(c: &Console, turn: u64, section: &str) -> Reply {
    let all = match c.computer() {
        Ok(v) => v,
        Err(e) => return Reply::Unread(e.text(lang())),
    };
    let parts = extra(section).iter().filter_map(|(k, path)| match c.computer_call("GET", path, None) {
        Ok(v) => Some((*k, v)),
        Err(e) => {
            log::info!("réglages de l'ordinateur : {path} pas lu ({})", e.kind());
            None
        }
    });
    Reply::Read { turn, all, parts: parts.collect() }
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
