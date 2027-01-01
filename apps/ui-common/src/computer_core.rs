//! Les réglages de l'ordinateur, demandés à sa Station (`/api/computer`, docs/droits.md) par la couche appareil de Linux et
//! de LG. Lectures et changements passent l'un après l'autre, hors du fil de l'interface : une réponse ne double pas la
//! suivante ; ce qui dure (essayer un écran, chercher une version, une vidéo) a son propre fil. Ce que l'on en fait :
//! [`crate::computer`].

use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use kybernow_core::computer::SettingsError;
use kybernow_core::console::{Console, Info};
use serde_json::json;

use crate::computer::{Ask, Reply, Rights, extra};

fn lang() -> kybernow_core::i18n::Lang {
    kybernow_core::i18n::current()
}

/// Ce que cet appareil peut régler, d'après la réponse de la Station.
pub fn rights(info: &Info) -> Rights {
    let a = info.settings_access();
    Rights { kind: a.kind().into(), text: a.text(lang()), restart: info.can_restart(), update: info.can_update(), direct: info.direct.as_ref().map(|d| d.allowed() != kybernow_core::direct::Allowed::Off) }
}

type Work = Box<dyn FnOnce() + Send>;

/// Fait ce travail : à la suite des autres, ou sur son fil quand il dure.
pub fn queue(ask: &Ask, work: impl FnOnce() + Send + 'static) {
    if matches!(ask, Ask::TryScreen | Ask::Check | Ask::Download { .. }) {
        std::thread::Builder::new().name("reglages-long".into()).spawn(work).ok();
        return;
    }
    static LINE: OnceLock<Sender<Work>> = OnceLock::new();
    let line = LINE.get_or_init(|| {
        let (tx, rx) = channel::<Work>();
        std::thread::Builder::new().name("reglages".into()).spawn(move || for w in rx { w() }).ok();
        tx
    });
    let _ = line.send(Box::new(work));
}

/// Pose la demande à la Station ; chaque réponse va à `say`. `away` : l'ordinateur n'est joignable que par le relais.
/// Une vidéo est à l'app : elle seule sait où la ranger.
pub fn ask(c: &Console, away: bool, ask: Ask, say: &dyn Fn(Reply)) {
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
            say(read(c, turn, section))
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
        Ask::Download { name, .. } => say(Reply::NotDownloaded { name, text: String::new() }),
    }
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
