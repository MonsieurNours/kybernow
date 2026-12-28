// `kybernow-display text-field` : le type du champ qui a le clavier
// (docs/clavier-automatique.md), pour kycontroller (correctif Kyber 0093, qui
// le lance pendant qu'une app sans clavier regarde l'ordinateur, et l'arrête).
//
// Une ligne par changement sur la sortie, « <type> <verrouillé : 0 ou 1> » ;
// la même ligne de nouveau quand la personne clique dans le champ qui a déjà
// le clavier (le curseur du texte y bouge). `unknown` quand le bureau ne sait
// pas : pas d'AT-SPI, une app qui ne dit rien.
//
// Lu par AT-SPI, le bus d'accessibilité de GNOME et de KDE : le rôle de
// l'élément et ses états, jamais son texte ni son nom. Rien n'est écrit au
// journal. Le verrouillage vient de logind (`LockedHint`), que tiennent GNOME
// et KDE. Chromium, Electron et certaines apps Qt ne disent rien tant qu'aucun
// outil d'accessibilité n'a été allumé : KyberNow ne l'allume pas pour eux.
//
// Ne jamais demander l'arbre d'une app (`org.a11y.atspi.Cache.GetItems`, ce
// que fait libatspi dès qu'on lui demande le bureau) : GNOME Shell 46 en
// plante, et la session avec (vu le 28/12/2026 avec un outil d'essai). On ne
// questionne que l'élément qui vient de dire qu'il a pris le clavier.

use std::collections::HashMap;
use std::io::Write;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use zbus::blocking::{Connection, MessageIterator, connection::Builder, fdo::DBusProxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Structure, Value};
use zbus::{MatchRule, message::Type};

const REGISTRY: &str = "org.a11y.atspi.Registry";
const REGISTRY_PATH: &str = "/org/a11y/atspi/registry";
const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
/// Une app qui ne répond pas : « ne sait pas », plutôt qu'une attente.
const ANSWER_WITHIN: Duration = Duration::from_millis(500);
const LOCK_EVERY: Duration = Duration::from_secs(1);
/// Taper bouge aussi le curseur du texte : une redite par seconde au plus.
const AGAIN_EVERY: Duration = Duration::from_millis(900);

/// `AtspiRole`.
const ROLE_PASSWORD_TEXT: u32 = 40;
const ROLE_SPIN_BUTTON: u32 = 52;
const ROLE_TERMINAL: u32 = 60;
/// `AtspiStateType::Editable`, dans le premier des deux mots de l'état.
const STATE_EDITABLE: u32 = 1 << 7;
/// `AtspiStateType::Focused`, dans le même mot.
const STATE_FOCUSED: u32 = 1 << 12;

fn kind_of(role: u32, editable: bool) -> &'static str {
    match role {
        ROLE_PASSWORD_TEXT => "password",
        ROLE_SPIN_BUTTON => "number",
        ROLE_TERMINAL => "text",
        _ if editable => "text",
        _ => "elsewhere",
    }
}

/// Un événement d'AT-SPI, réduit à ce qui sert.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Heard {
    /// Cet élément a pris le clavier (son app, son chemin).
    Focused(String, String),
    /// Cet élément ne l'a plus ; celui qui le prend le dit juste après, s'il
    /// le dit.
    Lost(String, String),
    /// Une autre fenêtre vient au premier plan : elle dira ce qui y a le
    /// clavier, si elle le dit.
    Window,
    /// Le curseur du texte a bougé dans cet élément.
    Caret(String, String),
}

/// Ce qui est dit, et quand le redire.
#[derive(Default)]
struct Said {
    kind: &'static str,
    locked: bool,
    at: Option<Instant>,
}

impl Said {
    /// La ligne à écrire, s'il y en a une.
    fn line(
        &mut self,
        kind: &'static str,
        locked: bool,
        again: bool,
        now: Instant,
    ) -> Option<String> {
        let kind = match (locked, kind) {
            // L'écran de verrouillage : son champ est un mot de passe, que
            // le bureau le dise ou non.
            (true, _) => "password",
            (false, kind) => kind,
        };
        let changed = self.at.is_none() || self.kind != kind || self.locked != locked;
        let field = !matches!(kind, "unknown" | "elsewhere");
        let again = again
            && field
            && self
                .at
                .is_none_or(|at| now.duration_since(at) >= AGAIN_EVERY);
        if !changed && !again {
            return None;
        }
        *self = Said {
            kind,
            locked,
            at: Some(now),
        };
        Some(format!("{kind} {}", u8::from(locked)))
    }
}

/// Jusqu'à ce que la sortie se ferme.
pub fn run() -> Result<(), String> {
    let (tx, rx) = channel();
    let bus = match a11y_bus() {
        Ok(bus) => Some(bus),
        Err(e) => {
            super::log(&format!(
                "champ de texte : pas de bus d'accessibilité ({e})"
            ));
            None
        }
    };
    if let Some(bus) = &bus {
        listen(bus, &tx).map_err(|e| e.to_string())?;
    }
    follow(bus.as_ref(), &rx, tx)
}

/// `_tx` : garde le canal ouvert même sans bus d'accessibilité.
fn follow(
    bus: Option<&Connection>,
    rx: &Receiver<Heard>,
    _tx: Sender<Heard>,
) -> Result<(), String> {
    let session = Connection::system()
        .ok()
        .and_then(|system| Some((login_session(&system)?, system)));
    let mut out = std::io::stdout();
    let mut said = Said::default();
    let (mut kind, mut focused, mut locked) = ("unknown", None, false);
    let mut lock_read: Option<Instant> = None;
    loop {
        let mut again = false;
        match rx.recv_timeout(LOCK_EVERY) {
            Ok(Heard::Focused(app, path)) => {
                kind = bus
                    .and_then(|bus| classify(bus, &app, &path))
                    .unwrap_or("unknown");
                focused = Some((app, path));
            }
            Ok(Heard::Lost(app, path)) => {
                if focused == Some((app, path)) {
                    (kind, focused) = ("unknown", None);
                }
            }
            Ok(Heard::Window) => (kind, focused) = ("unknown", None),
            // Le curseur bouge ailleurs que dans l'élément connu : un champ
            // qui avait le clavier avant que l'agent n'écoute.
            Ok(Heard::Caret(app, path)) => {
                again = true;
                if focused.as_ref() != Some(&(app.clone(), path.clone())) {
                    again = bus.is_some_and(|bus| has_focus(bus, &app, &path));
                    if again {
                        kind = bus
                            .and_then(|bus| classify(bus, &app, &path))
                            .unwrap_or("unknown");
                        focused = Some((app, path));
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        if lock_read.is_none_or(|at| at.elapsed() >= LOCK_EVERY) {
            lock_read = Some(Instant::now());
            locked = session
                .as_ref()
                .is_some_and(|(path, system)| locked_hint(system, path));
        }
        if let Some(line) = said.line(kind, locked, again, Instant::now())
            && (writeln!(out, "{line}").is_err() || out.flush().is_err())
        {
            // kycontroller n'écoute plus.
            return Ok(());
        }
    }
}

fn a11y_bus() -> zbus::Result<Connection> {
    let session = Connection::session()?;
    let address: String = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )?
        .body()
        .deserialize()?;
    Builder::address(address.as_str())?
        .method_timeout(ANSWER_WITHIN)
        .max_queued(256)
        .build()
}

/// S'inscrit aux événements (les apps n'envoient que ceux que quelqu'un
/// demande) et les lit tous d'un seul flux, dans l'ordre du bus : « perdu »
/// d'un champ et « gagné » du suivant se suivent de près.
fn listen(bus: &Connection, tx: &Sender<Heard>) -> zbus::Result<()> {
    for event in [
        "object:state-changed:focused",
        "object:text-caret-moved",
        "window:activate",
        "window:deactivate",
    ] {
        // Trois arguments depuis at-spi2-core 2.48, un seul avant.
        let recent = bus.call_method(
            Some(REGISTRY),
            REGISTRY_PATH,
            Some(REGISTRY),
            "RegisterEvent",
            &(event, Vec::<String>::new(), ""),
        );
        if recent.is_err() {
            let _ = bus.call_method(
                Some(REGISTRY),
                REGISTRY_PATH,
                Some(REGISTRY),
                "RegisterEvent",
                &(event,),
            );
        }
    }
    // Tout ce qui arrive sur ce bus : les signaux demandés, et les réponses à
    // nos questions, que `heard` écarte. Ouvert avant les inscriptions.
    let messages = MessageIterator::from(bus);
    let daemon = DBusProxy::new(bus)?;
    for (interface, member) in [
        ("org.a11y.atspi.Event.Object", "StateChanged"),
        ("org.a11y.atspi.Event.Object", "TextCaretMoved"),
        ("org.a11y.atspi.Event.Window", "Activate"),
        ("org.a11y.atspi.Event.Window", "Deactivate"),
        // GTK 4 les écrit en minuscules.
        ("org.a11y.atspi.Event.Window", "activate"),
        ("org.a11y.atspi.Event.Window", "deactivate"),
    ] {
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface(interface)?
            .member(member)?
            .build();
        daemon.add_match_rule(rule)?;
    }
    let tx = tx.clone();
    std::thread::spawn(move || {
        for message in messages.flatten() {
            if let Some(heard) = heard(&message)
                && tx.send(heard).is_err()
            {
                return;
            }
        }
    });
    Ok(())
}

fn heard(message: &zbus::Message) -> Option<Heard> {
    let header = message.header();
    if header.message_type() != Type::Signal {
        return None;
    }
    let source = || Some((header.sender()?.to_string(), header.path()?.to_string()));
    match header.member()?.as_str() {
        "Activate" | "Deactivate" | "activate" | "deactivate" => Some(Heard::Window),
        "TextCaretMoved" => source().map(|(app, path)| Heard::Caret(app, path)),
        "StateChanged" => {
            // `(siiva{sv})`, ou `(siiv(so))` avant at-spi2-core 2.48 : le nom
            // de l'état et s'il est gagné viennent d'abord dans les deux.
            let body = message.body();
            let body = body.deserialize::<Structure<'_>>().ok()?;
            let [Value::Str(state), Value::I32(gained), ..] = body.fields() else {
                return None;
            };
            if state.as_str() != "focused" {
                return None;
            }
            let (app, path) = source()?;
            Some(if *gained != 0 {
                Heard::Focused(app, path)
            } else {
                Heard::Lost(app, path)
            })
        }
        _ => None,
    }
}

fn has_focus(bus: &Connection, app: &str, path: &str) -> bool {
    bus.call_method(Some(app), path, Some(ACCESSIBLE), "GetState", &())
        .ok()
        .and_then(|reply| reply.body().deserialize::<Vec<u32>>().ok())
        .is_some_and(|state| state.first().is_some_and(|word| word & STATE_FOCUSED != 0))
}

fn classify(bus: &Connection, app: &str, path: &str) -> Option<&'static str> {
    let ask = |method| {
        bus.call_method(Some(app), path, Some(ACCESSIBLE), method, &())
            .ok()
    };
    let role: u32 = ask("GetRole")?.body().deserialize().ok()?;
    let state: Vec<u32> = ask("GetState")?.body().deserialize().ok()?;
    Some(kind_of(
        role,
        state.first().is_some_and(|word| word & STATE_EDITABLE != 0),
    ))
}

/// La session graphique de ce compte, pour logind.
fn login_session(system: &Connection) -> Option<String> {
    // Par le numéro du compte : `user/self` n'existe pas pour un processus
    // hors d'une session.
    // SAFETY: sans argument, n'échoue jamais.
    let uid = unsafe { libc::getuid() };
    let user: OwnedObjectPath = system
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "GetUser",
            &(uid,),
        )
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    let reply = system
        .call_method(
            Some("org.freedesktop.login1"),
            &user,
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.login1.User", "Display"),
        )
        .ok()?;
    let value: OwnedValue = reply.body().deserialize().ok()?;
    let session = value.downcast_ref::<Structure<'_>>().ok()?;
    match session.fields() {
        [_, Value::ObjectPath(path)] => Some(path.to_string()),
        _ => None,
    }
}

fn locked_hint(system: &Connection, session: &str) -> bool {
    system
        .call_method(
            Some("org.freedesktop.login1"),
            session,
            Some("org.freedesktop.DBus.Properties"),
            "GetAll",
            &("org.freedesktop.login1.Session",),
        )
        .ok()
        .and_then(|reply| {
            reply
                .body()
                .deserialize::<HashMap<String, OwnedValue>>()
                .ok()
        })
        .and_then(|all| all.get("LockedHint").and_then(|v| bool::try_from(v).ok()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles() {
        assert_eq!(kind_of(ROLE_PASSWORD_TEXT, true), "password");
        assert_eq!(kind_of(ROLE_SPIN_BUTTON, true), "number");
        assert_eq!(kind_of(ROLE_TERMINAL, false), "text");
        // Un champ (79), puis le même en lecture seule ; un bouton (43).
        assert_eq!(kind_of(79, true), "text");
        assert_eq!(kind_of(79, false), "elsewhere");
        assert_eq!(kind_of(43, false), "elsewhere");
    }

    #[test]
    fn said_once_then_again_for_a_click() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut said = Said::default();
        assert_eq!(
            said.line("unknown", false, false, at(0)).as_deref(),
            Some("unknown 0")
        );
        assert_eq!(said.line("unknown", false, true, at(2000)), None);
        assert_eq!(
            said.line("text", false, false, at(3000)).as_deref(),
            Some("text 0")
        );
        // Le clic qui a choisi le champ, puis la frappe : pas de redite tout de suite.
        assert_eq!(said.line("text", false, true, at(3100)), None);
        assert_eq!(
            said.line("text", false, true, at(4000)).as_deref(),
            Some("text 0")
        );
        assert_eq!(said.line("text", false, false, at(9000)), None);
    }

    #[test]
    fn only_signals_are_heard() {
        let caret = |signal: bool| {
            let path = "/org/a11y/atspi/accessible/7";
            let message =
                zbus::Message::signal(path, "org.a11y.atspi.Event.Object", "TextCaretMoved")
                    .unwrap()
                    .sender(":1.7")
                    .unwrap()
                    .build(&())
                    .unwrap();
            match signal {
                true => message,
                // Une question qui porterait le même nom.
                false => zbus::Message::method_call(path, "TextCaretMoved")
                    .unwrap()
                    .sender(":1.7")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            }
        };
        assert_eq!(
            heard(&caret(true)),
            Some(Heard::Caret(
                ":1.7".into(),
                "/org/a11y/atspi/accessible/7".into()
            ))
        );
        assert_eq!(heard(&caret(false)), None);
    }

    #[test]
    fn the_lock_screen_asks_for_a_password() {
        let now = Instant::now();
        let mut said = Said::default();
        assert_eq!(
            said.line("elsewhere", true, false, now).as_deref(),
            Some("password 1")
        );
        assert_eq!(
            said.line("elsewhere", false, false, now).as_deref(),
            Some("elsewhere 0")
        );
    }
}
