//! Bureau KDE Plasma (KWin) : écrans et capture par le protocole Wayland de
//! KWin `zkde_screencast_unstable_v1`, disposition par `kscreen-doctor`.
//!
//! - Écrans virtuels : `stream_virtual_output` (version 2 du protocole,
//!   Plasma 5.25 et après), à la taille donnée (en points, avec l'échelle) ;
//!   le flux PipeWire arrive avec l'événement `created`. Une autre taille
//!   demande un nouvel écran.
//! - Écrans de l'ordinateur : `stream_output` sur leur `wl_output`, sans le
//!   dialogue du portail.
//! - KWin ne donne ce protocole qu'aux programmes qui y ont droit : un
//!   fichier `.desktop` installé dont `Exec` est cet agent et qui nomme
//!   l'interface dans `X-KDE-Wayland-Interfaces` (le paquet le pose :
//!   `fr.leslignesclaires.kybernow.station.display.desktop`).
//! - Disposition : `kscreen-doctor` (activer, placer, échelle, priorité ;
//!   les écrans absents de la disposition sont désactivés). Places en points.
//!
//! Les écrans virtuels vivent avec la connexion Wayland de l'agent : s'il
//! s'arrête, KWin les retire.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::backend::ObjectId;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle};

use crate::{Cast, CastKey, Desk, Mon, Place, Recorder, Result, err, log, same_output, serial_of};

#[allow(dead_code, non_camel_case_types, non_upper_case_globals, clippy::all)]
pub mod proto {
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use wayland_backend;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/zkde-screencast-unstable-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/zkde-screencast-unstable-v1.xml");
}

use proto::zkde_screencast_stream_unstable_v1::{self as zstream, ZkdeScreencastStreamUnstableV1};
use proto::zkde_screencast_unstable_v1::ZkdeScreencastUnstableV1;

/// Pointeur hors de l'image (`pointer.hidden`) : chaque appareil dessine le sien.
const POINTER_HIDDEN: u32 = 1;
/// Nom des écrans virtuels de la Station : « KyberNow-1 », « KyberNow-2 »…
pub const VIRTUAL_PREFIX: &str = "KyberNow-";
/// Fréquence que KWin donne à tout écran virtuel.
const KWIN_REFRESH: u32 = 60;

enum StreamEvent {
    Created(u32),
    Failed(String),
    Closed,
}

#[derive(Default)]
struct State {
    screencast: Option<ZkdeScreencastUnstableV1>,
    /// Écrans annoncés par KWin : l'objet, le nom de l'objet global (pour son
    /// retrait) et le connecteur. Un écran éteint puis rallumé revient sous
    /// un nouvel objet global.
    outputs: Vec<(wl_output::WlOutput, u32, Option<String>)>,
    /// Événements des flux qu'on attend, par objet (le numéro de protocole
    /// est réutilisé par KWin, l'objet non : STLIN-11).
    waiting: HashSet<ObjectId>,
    events: HashMap<ObjectId, StreamEvent>,
    /// Captures établies que KWin a fermées (numéro de protocole), à relever.
    closed: Vec<u32>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(state: &mut Self, registry: &wl_registry::WlRegistry, event: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
        match event {
            wl_registry::Event::Global { name, interface, version } => match interface.as_str() {
                "zkde_screencast_unstable_v1" => state.screencast = Some(registry.bind(name, version.min(3), qh, ())),
                // Version 4 : l'événement `name` donne le connecteur (« HDMI-A-1 »).
                "wl_output" => state.outputs.push((registry.bind(name, version.min(4), qh, ()), name, None)),
                _ => {}
            },
            wl_registry::Event::GlobalRemove { name } => state.outputs.retain(|(_, global, _)| *global != name),
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(state: &mut Self, output: &wl_output::WlOutput, event: wl_output::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event
            && let Some(slot) = state.outputs.iter_mut().find(|(o, ..)| o == output)
        {
            slot.2 = Some(name);
        }
    }
}

impl Dispatch<ZkdeScreencastUnstableV1, ()> for State {
    fn event(_: &mut Self, _: &ZkdeScreencastUnstableV1, _: <ZkdeScreencastUnstableV1 as Proxy>::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZkdeScreencastStreamUnstableV1, ()> for State {
    fn event(state: &mut Self, stream: &ZkdeScreencastStreamUnstableV1, event: zstream::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        let id = stream.id();
        let ev = match event {
            zstream::Event::Created { node } => StreamEvent::Created(node),
            zstream::Event::Failed { error } => StreamEvent::Failed(error),
            zstream::Event::Closed => StreamEvent::Closed,
        };
        if state.waiting.contains(&id) {
            state.events.insert(id, ev);
        } else if matches!(ev, StreamEvent::Closed | StreamEvent::Failed(_)) {
            // Une capture établie fermée par KWin : l'agent la retire.
            state.closed.push(id.protocol_id());
        }
    }
}

pub struct Kde {
    queue: EventQueue<State>,
    state: State,
    streams: HashMap<u32, ZkdeScreencastStreamUnstableV1>,
    /// Écran virtuel au-delà de 60 Hz : la capture lue, et le flux qui a créé
    /// l'écran, à garder ouvert tant que l'écran sert.
    creators: HashMap<u32, u32>,
    _conn: Connection,
}

impl Kde {
    /// Connexion au compositeur ; échoue si KWin ne donne pas le protocole.
    pub fn new() -> Result<Self> {
        let conn = Connection::connect_to_env().map_err(err("connexion Wayland"))?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut state = State::default();
        // Deux allers-retours : les objets, puis leurs premiers événements (noms).
        queue.roundtrip(&mut state).map_err(err("Wayland"))?;
        queue.roundtrip(&mut state).map_err(err("Wayland"))?;
        if state.screencast.is_none() {
            return Err("KWin ne donne pas zkde_screencast_unstable_v1 à cet agent (fichier .desktop de la Station absent ?)".into());
        }
        Ok(Self { queue, state, streams: HashMap::new(), creators: HashMap::new(), _conn: conn })
    }

    /// Attend le flux PipeWire du `stream` (5 s au plus).
    fn wait(&mut self, stream: ZkdeScreencastStreamUnstableV1) -> Result<Cast> {
        let object = stream.id();
        self.state.waiting.insert(object.clone());
        let result = self.wait_events(&stream, &object);
        self.state.waiting.remove(&object);
        self.state.events.remove(&object);
        result
    }

    fn wait_events(&mut self, stream: &ZkdeScreencastStreamUnstableV1, object: &ObjectId) -> Result<Cast> {
        let id = object.protocol_id();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            self.queue.roundtrip(&mut self.state).map_err(err("Wayland"))?;
            match self.state.events.remove(object) {
                Some(StreamEvent::Created(node)) => {
                    self.streams.insert(id, stream.clone());
                    return Ok(Cast { key: CastKey::Kde(id), node, serial: serial_of(node) });
                }
                Some(StreamEvent::Failed(e)) => {
                    stream.close();
                    return Err(format!("KWin refuse le flux : {e}"));
                }
                Some(StreamEvent::Closed) => {
                    stream.close();
                    return Err("KWin a fermé le flux".into());
                }
                None if Instant::now() > deadline => {
                    stream.close();
                    return Err("KWin n'a pas donné de flux PipeWire en 5 s".into());
                }
                None => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    }

    fn screencast(&self) -> Result<&ZkdeScreencastUnstableV1> {
        self.state.screencast.as_ref().ok_or_else(|| "zkde_screencast absent".to_string())
    }
}

/// L'écran a-t-il ce mode ? Une taille que `kscreen-doctor` ne dit pas ne compte pas.
fn has_mode(m: &Mon, width: u32, height: u32, refresh: u32) -> bool {
    m.refresh == refresh && (m.width == 0 || (m.width, m.height) == (width, height))
}

/// Met l'écran créé sous le nom `made` à ce mode ; rend le connecteur que KWin
/// lui donne. `doctor` : `kscreen-doctor`.
fn raise(doctor: &mut dyn FnMut(&[String]) -> Result<String>, made: &str, width: u32, height: u32, refresh: u32) -> Result<String> {
    fn find(doctor: &mut dyn FnMut(&[String]) -> Result<String>, made: &str) -> Result<(Mon, String)> {
        let text = doctor(&["-o".into()])?;
        let mon = parse_outputs(&text).into_iter().find(|m| same_output(&m.connector, made)).ok_or_else(|| format!("écran {made} absent"))?;
        Ok((mon, text))
    }
    let (mon, text) = find(doctor, made)?;
    if has_mode(&mon, width, height, refresh) {
        return Ok(mon.connector);
    }
    let output = format!("output.{}", mon.connector);
    let mode = format!("{output}.mode.{width}x{height}@{refresh}");
    // KWin garde les modes ajoutés d'une session à l'autre : le mode peut déjà exister.
    let _ = doctor(std::slice::from_ref(&mode));
    if !has_mode(&find(doctor, made)?.0, width, height, refresh) {
        // Ceux d'avant partent d'abord, le dernier en premier (leurs numéros se
        // suivent) : « Comme la fenêtre » en laisserait un par taille. Cet
        // écran n'est qu'à la Station.
        let old: Vec<String> = (0..custom_modes(&text, &mon.connector)).rev().map(|n| format!("{output}.removeCustomMode.{n}")).collect();
        if !old.is_empty()
            && let Err(e) = doctor(&old)
        {
            log(&format!("modes d'avant de l'écran {made} gardés : {e}"));
        }
        doctor(&[format!("{output}.addCustomMode.{width}.{height}.{}.full", refresh * 1000)])?;
        doctor(&[mode])?;
    }
    let (now, _) = find(doctor, made)?;
    if has_mode(&now, width, height, refresh) {
        return Ok(mon.connector);
    }
    Err(format!("KWin reste à {}x{} à {} Hz", now.width, now.height, now.refresh))
}

/// KWin a fermé le flux `closed` d'un écran virtuel qui en a deux : la capture
/// à déclarer perdue, et l'autre flux, à fermer aussi (sinon l'écran reste).
fn partner(creators: &mut HashMap<u32, u32>, closed: u32) -> (u32, Option<u32>) {
    if let Some(creator) = creators.remove(&closed) {
        return (closed, Some(creator));
    }
    match creators.iter().find(|(_, creator)| **creator == closed).map(|(read, _)| *read) {
        Some(read) => {
            creators.remove(&read);
            (read, Some(read))
        }
        None => (closed, None),
    }
}

impl Recorder for Kde {
    fn virtual_output(&mut self, slot: usize, width: u32, height: u32, hidpi: bool) -> Result<(Cast, Option<String>)> {
        let scale = if hidpi { 2.0 } else { 1.0 };
        let name = format!("{VIRTUAL_PREFIX}{}", slot + 1);
        let qh = self.queue.handle();
        let stream = self.screencast()?.stream_virtual_output(
            name.clone(),
            (f64::from(width) / scale).round() as i32,
            (f64::from(height) / scale).round() as i32,
            scale,
            POINTER_HIDDEN,
            &qh,
            (),
        );
        // Le nom que KWin donne à l'écran varie (« Virtual-KyberNow-1 » sous
        // Plasma 6) : la disposition le retrouve par son nom (`same_output`).
        Ok((self.wait(stream)?, Some(name)))
    }

    fn monitor(&mut self, connector: &str) -> Result<Cast> {
        // Un écran rallumé revient comme un nouveau `wl_output` : son objet,
        // puis son nom, arrivent en deux allers-retours.
        let _ = self.queue.roundtrip(&mut self.state);
        let _ = self.queue.roundtrip(&mut self.state);
        let output = self
            .state
            .outputs
            .iter()
            .rev()
            .find(|(_, _, n)| n.as_deref() == Some(connector))
            .map(|(o, ..)| o.clone())
            .ok_or_else(|| format!("écran {connector} inconnu de KWin"))?;
        let qh = self.queue.handle();
        let stream = self.screencast()?.stream_output(&output, POINTER_HIDDEN, &qh, ());
        self.wait(stream)
    }

    /// KWin crée ses écrans virtuels à 60 Hz et plafonne leur flux à la fréquence
    /// qu'ils ont à ce moment-là : on change le mode, puis on ouvre un second flux.
    fn set_refresh(&mut self, cast: Cast, connector: Option<&str>, width: u32, height: u32, refresh: u32) -> Cast {
        let refresh = refresh.max(KWIN_REFRESH);
        let (Some(made), &CastKey::Kde(creator)) = (connector, &cast.key) else { return cast };
        let raised = raise(&mut |args| KdeDesk::doctor(args), made, width, height, refresh);
        if refresh <= KWIN_REFRESH {
            if let Err(e) = raised {
                log(&format!("mode de l'écran {made} : {e}"));
            }
            return cast;
        }
        match raised.and_then(|name| self.monitor(&name)) {
            Ok(faster) => {
                if let CastKey::Kde(id) = faster.key {
                    self.creators.insert(id, creator);
                }
                log(&format!("écran {made} passé à {refresh} Hz"));
                faster
            }
            Err(e) => {
                log(&format!("écran {made} laissé à {KWIN_REFRESH} Hz : {e}"));
                cast
            }
        }
    }

    fn stop(&mut self, cast: &Cast) {
        if let CastKey::Kde(id) = cast.key {
            let creator = self.creators.remove(&id);
            for stream in [Some(id), creator].into_iter().flatten().filter_map(|id| self.streams.remove(&id)) {
                stream.close();
            }
            let _ = self.queue.roundtrip(&mut self.state);
        }
    }

    fn pump(&mut self) {
        let _ = self.queue.roundtrip(&mut self.state);
    }

    fn lost(&mut self) -> Vec<CastKey> {
        let mut lost = Vec::new();
        for id in std::mem::take(&mut self.state.closed) {
            if self.streams.remove(&id).is_none() {
                continue;
            }
            let (read, other) = partner(&mut self.creators, id);
            if let Some(stream) = other.and_then(|id| self.streams.remove(&id)) {
                stream.close();
            }
            lost.push(CastKey::Kde(read));
        }
        if !lost.is_empty() {
            let _ = self.queue.roundtrip(&mut self.state);
        }
        lost
    }
}

/// Disposition par `kscreen-doctor` (Plasma 5.27 et 6).
pub struct KdeDesk;

/// Les blocs « Output: » de `kscreen-doctor -o`, sans couleurs, un par ligne :
/// Plasma 6 écrit une propriété par ligne (indentée), Plasma 5.27 tout sur une ligne.
fn blocks(text: &str) -> Vec<String> {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            for d in chars.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            plain.push(c);
        }
    }
    let mut blocks: Vec<String> = Vec::new();
    for line in plain.lines() {
        if line.starts_with(char::is_whitespace) && !blocks.is_empty() {
            let last = blocks.last_mut().unwrap();
            last.push(' ');
            last.push_str(line.trim());
        } else {
            blocks.push(line.trim().to_string());
        }
    }
    blocks
}

/// Modes ajoutés à l'écran `connector` : « Custom modes: 0: 1920x1200@120.00 1: … », ou « None ».
fn custom_modes(text: &str, connector: &str) -> usize {
    let Some(block) = blocks(text).into_iter().find(|b| {
        let mut words = b.split_whitespace();
        words.next() == Some("Output:") && words.nth(1) == Some(connector)
    }) else {
        return 0;
    };
    let Some((_, list)) = block.split_once("Custom modes:") else { return 0 };
    let words: Vec<&str> = list.split_whitespace().collect();
    words
        .chunks(2)
        .enumerate()
        .take_while(|(n, pair)| matches!(pair, [number, mode] if *number == format!("{n}:") && mode.contains('x') && mode.contains('@')))
        .count()
}

/// Les écrans de `kscreen-doctor -o`.
pub fn parse_outputs(text: &str) -> Vec<Mon> {
    blocks(text)
        .iter()
        .filter_map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            if words.first() != Some(&"Output:") {
                return None;
            }
            let name = words.get(2)?.to_string();
            let after = |key: &str| words.iter().position(|w| *w == key).and_then(|i| words.get(i + 1)).copied();
            // Plasma 6 n'écrit ni « enabled » ni « disabled » pour un écran
            // virtuel : allumé sauf s'il est dit éteint.
            let enabled = !words.contains(&"disabled");
            let priority: u32 = after("priority").and_then(|p| p.parse().ok()).unwrap_or(0);
            // Mode courant : « 0:1920x1080@60*! » (l'astérisque).
            let (width, height, refresh) = words
                .iter()
                .find(|w| w.contains('*') && w.contains('x') && w.contains('@'))
                .and_then(|w| {
                    let mode = w.split(':').nth(1)?.trim_end_matches(['*', '!']);
                    let (size, hz) = mode.split_once('@')?;
                    let (w, h) = size.split_once('x')?;
                    Some((w.parse().ok()?, h.parse().ok()?, hz.parse::<f64>().ok()?.round() as u32))
                })
                .unwrap_or((0, 0, 60));
            let (x, y) = after("Geometry:")
                .and_then(|p| p.split_once(','))
                .and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))
                .unwrap_or((0, 0));
            let scale = after("Scale:").and_then(|s| s.parse().ok()).unwrap_or(1.0);
            Some(Mon {
                // Plasma 6 nomme l'écran « Virtual-KyberNow-1 », Plasma 5.27 « KyberNow-1 ».
                virt: name.contains(VIRTUAL_PREFIX),
                connector: name,
                enabled,
                x,
                y,
                width,
                height,
                refresh,
                scale,
                turn: 0,
                primary: enabled && priority == 1,
                scales: vec![1.0, 1.25, 1.5, 1.75, 2.0],
            })
        })
        .collect()
}

impl KdeDesk {
    fn doctor(args: &[String]) -> Result<String> {
        let out = Command::new("kscreen-doctor").args(args).output().map_err(err("kscreen-doctor"))?;
        if !out.status.success() {
            return Err(format!("kscreen-doctor : {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

impl Desk for KdeDesk {
    fn name(&self) -> &'static str {
        "KDE"
    }

    fn monitors(&self) -> Result<Vec<Mon>> {
        Ok(parse_outputs(&Self::doctor(&["-o".into()])?))
    }

    fn physical_units(&self) -> Result<bool> {
        Ok(false)
    }

    fn apply(&self, places: &[Place]) -> Result<()> {
        let mons = self.monitors()?;
        let mut args = Vec::new();
        // Priorité : 1 pour le principal, puis dans l'ordre de la disposition.
        let mut rank = 1;
        for p in places.iter().filter(|p| p.primary).chain(places.iter().filter(|p| !p.primary)) {
            let o = format!("output.{}", p.connector);
            args.push(format!("{o}.enable"));
            args.push(format!("{o}.position.{},{}", p.x, p.y));
            args.push(format!("{o}.scale.{}", p.scale));
            args.push(format!("{o}.priority.{rank}"));
            rank += 1;
        }
        for m in mons.iter().filter(|m| m.enabled && !places.iter().any(|p| p.connector == m.connector)) {
            args.push(format!("output.{}.disable", m.connector));
        }
        if args.is_empty() {
            return Ok(());
        }
        Self::doctor(&args).map(|_| ()).inspect_err(|e| log(&format!("disposition KDE : {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::parse_outputs;

    /// Un faux KWin, un seul écran : ses modes, le sien, et ce qu'on lui a demandé.
    struct Kwin {
        mode: String,
        custom: Vec<String>,
        asked: Vec<String>,
    }

    impl Kwin {
        fn new(mode: &str, custom: &[&str]) -> Self {
            Kwin { mode: mode.into(), custom: custom.iter().map(|m| (*m).to_string()).collect(), asked: Vec::new() }
        }

        fn doctor(&mut self, args: &[String]) -> crate::Result<String> {
            for arg in args {
                let Some(ask) = arg.strip_prefix("output.Virtual-KyberNow-1.") else {
                    let custom: String = self.custom.iter().enumerate().map(|(n, m)| format!("\t\t{n}: {m}.00\n")).collect();
                    let custom = if custom.is_empty() { " None\n".to_string() } else { format!("\n{custom}") };
                    return Ok(format!("Output: 1 DP-1\n\tenabled\n\tModes:  0:2560x1440@60*!\n\tCustom modes: None\nOutput: 2 Virtual-KyberNow-1\n\tpriority 1\n\tModes:  0:{}*!\n\tCustom modes:{custom}\tGeometry: 0,0 1920x1200\n", self.mode));
                };
                self.asked.push(ask.to_string());
                let words: Vec<&str> = ask.split('.').collect();
                match words[0] {
                    "mode" if self.custom.iter().any(|m| m == words[1]) || words[1].ends_with("@60") => self.mode = words[1].to_string(),
                    "mode" => {}
                    "addCustomMode" => self.custom.push(format!("{}x{}@{}", words[1], words[2], words[3].parse::<u32>().unwrap() / 1000)),
                    "removeCustomMode" => drop(self.custom.remove(words[1].parse().unwrap())),
                    other => panic!("{other}"),
                }
            }
            Ok(String::new())
        }

        fn raise(&mut self, width: u32, height: u32, refresh: u32) -> crate::Result<String> {
            super::raise(&mut |args| self.doctor(args), "KyberNow-1", width, height, refresh)
        }
    }

    #[test]
    fn mode_ajoute_au_dela_de_60_hz() {
        let mut kwin = Kwin::new("1920x1200@60", &[]);
        assert_eq!(kwin.raise(1920, 1200, 120).unwrap(), "Virtual-KyberNow-1");
        assert_eq!((kwin.mode.as_str(), kwin.custom.len()), ("1920x1200@120", 1));
        // Le même écran ensuite : rien à demander.
        kwin.asked.clear();
        kwin.raise(1920, 1200, 120).unwrap();
        assert!(kwin.asked.is_empty());
    }

    /// KWin rend l'écran dans son ancien mode : la bonne fréquence ne suffit pas.
    #[test]
    fn la_taille_compte_autant_que_la_frequence() {
        let mut kwin = Kwin::new("1920x1200@120", &["1920x1200@120"]);
        kwin.raise(2560, 1440, 120).unwrap();
        assert_eq!(kwin.mode, "2560x1440@120");
        let mut kwin = Kwin::new("1920x1200@60", &[]);
        kwin.raise(1280, 800, 60).unwrap();
        assert_eq!((kwin.mode.as_str(), kwin.custom.len()), ("1280x800@60", 0), "un mode à 60 Hz existe déjà");
    }

    /// Chaque taille de « Comme la fenêtre » ajoute un mode, et KWin les garde : un seul reste.
    #[test]
    fn les_modes_ne_s_accumulent_pas() {
        let mut kwin = Kwin::new("1920x1200@60", &["800x600@120", "1000x700@120"]);
        for (width, height) in [(1400, 900), (1500, 950), (1600, 1000)] {
            kwin.raise(width, height, 120).unwrap();
            assert_eq!(kwin.custom, [format!("{width}x{height}@120")]);
        }
        assert_eq!(kwin.asked[1..3], ["removeCustomMode.1", "removeCustomMode.0"]);
    }

    #[test]
    fn un_refus_de_kwin_se_dit() {
        let mut stuck = |args: &[String]| if args[0] == "-o" { Kwin::new("1920x1200@60", &[]).doctor(args) } else { Ok(String::new()) };
        let e = super::raise(&mut stuck, "KyberNow-1", 1920, 1200, 120).unwrap_err();
        assert_eq!(e, "KWin reste à 1920x1200 à 60 Hz");
    }

    /// KWin ferme un des deux flux d'un écran : l'autre se ferme aussi, et la capture lue est perdue.
    #[test]
    fn les_deux_flux_partent_ensemble() {
        let mut creators = std::collections::HashMap::from([(20, 10), (21, 11)]);
        assert_eq!(super::partner(&mut creators, 20), (20, Some(10)), "le second : le créateur suit");
        assert_eq!(super::partner(&mut creators, 11), (21, Some(21)), "le créateur : la capture lue suit");
        assert!(creators.is_empty(), "oubliés");
        assert_eq!(super::partner(&mut creators, 30), (30, None), "un écran de l'ordinateur");
    }

    #[test]
    fn reads_kscreen_doctor() {
        let text = "\u{1b}[01;32mOutput: \u{1b}[0;0m1 Virtual-0 \u{1b}[01;32menabled\u{1b}[0;0m \u{1b}[01;32mconnected\u{1b}[0;0m \u{1b}[01;32mpriority 1\u{1b}[0;0m \u{1b}[01;33mUnknown\u{1b}[01;34m Modes: \u{1b}[0;0m0:\u{1b}[01;32m1920x1080@60*\u{1b}[0;0m! \u{1b}[01;33mGeometry: \u{1b}[0;0m0,0 1920x1080 \u{1b}[01;33mScale: \u{1b}[0;0m1 \u{1b}[01;33mRotation: \u{1b}[0;0m1\n\
Output: 2 KyberNow-1 enabled connected priority 2 Modes: 0:2560x1440@60*! Geometry: 1920,0 1280x720 Scale: 2 Rotation: 1\n\
Output: 3 HDMI-A-1 disabled connected Modes: 0:3840x2160@120*! Geometry: 0,0 3840x2160 Scale: 1.5\n";
        let m = parse_outputs(text);
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].connector.as_str(), m[0].enabled, m[0].primary, m[0].width, m[0].height), ("Virtual-0", true, true, 1920, 1080));
        assert!(m[1].virt && !m[1].primary);
        assert_eq!((m[1].x, m[1].y, m[1].scale), (1920, 0, 2.0));
        assert_eq!((m[2].enabled, m[2].refresh, m[2].scale), (false, 120, 1.5));
    }

    #[test]
    fn reads_kscreen_doctor_of_plasma_6() {
        let text = "Output: 1 Virtual-1 b2d68585\n\tenabled\n\tconnected\n\tpriority 1\n\tUnknown\n\tModes:  1:1280x1364@59.99*!  2:4096x2160@60.00\n\tGeometry: 0,0 1280x1364\n\tScale: 1\n\
Output: 2 Virtual-KyberNow-1 0f3a\n\tenabled\n\tconnected\n\tpriority 2\n\tModes:  1:2560x1440@60.00*!\n\tGeometry: 1280,0 1280x720\n\tScale: 2\n";
        let m = parse_outputs(text);
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].connector.as_str(), m[0].enabled, m[0].primary, m[0].width, m[0].refresh), ("Virtual-1", true, true, 1280, 60));
        assert!(m[1].virt && m[1].enabled && !m[1].primary);
        assert_eq!((m[1].width, m[1].height, m[1].x, m[1].scale), (2560, 1440, 1280, 2.0));
    }
}
