//! L'écran en plus sous Windows (docs/ecran-en-plus.md) : un écran SudoVDA posé
//! à côté de ceux de l'ordinateur, qui ne changent pas.
//!
//! Comme pour la veille ([`super::watch`]), le service de la session 0 ne voit
//! ni les écrans ni les fenêtres : un agent vit dans la session de l'écran tant
//! que l'écran en plus est là. Ils se parlent par `display-extra/`, réservé à
//! SYSTEM et aux administrateurs comme le dossier de données :
//!
//! 1. l'agent relève la place des fenêtres et écrit `noted` ;
//! 2. le service crée l'écran et le donne (`screen`) ;
//! 3. l'agent le place, écrit `placed`, puis remet les fenêtres que Windows a
//!    recalées ([`super::places`]) ;
//! 4. le service demande le départ (`leave`) : l'agent ramène les fenêtres,
//!    écrit `left`, et remet encore celles que le retrait déplace.
//!
//! Un service arrêté ne rafraîchit plus `run` et ne donne plus signe de vie au
//! pilote : l'écran disparaît seul, l'agent aussi.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::extra::{Ask, Extra};
use super::places::{self, Desk, Places, Rect};
use super::{Created, Mode, Placement, agent, sudovda, topology};

const DIR: &str = "display-extra";
/// Le rang de l'écran chez le pilote, hors de ceux d'une session (0 à 3).
const SLOT: usize = 8;
const STALE: Duration = Duration::from_secs(15);
/// L'agent relève les fenêtres en un instant ; Windows met jusqu'à 8 s à
/// activer un écran.
const NOTE_WAIT: Duration = Duration::from_secs(4);
const PLACE_WAIT: Duration = Duration::from_secs(12);
const LEAVE_WAIT: Duration = Duration::from_secs(4);

/// Écrit d'un coup : personne ne lit un fichier à moitié écrit.
fn write(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension(format!("{:08x}.tmp", rand::random::<u32>()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Le même écran pour le même appareil : Windows retrouve ses réglages.
fn guid(ask: &Ask) -> [u8; 16] {
    let mut g = *b"KyberNow-extra\0\0";
    g[12..].copy_from_slice(&ask.serial.to_le_bytes());
    g
}

/// L'écran en plus, vu du service.
pub struct Run {
    dir: PathBuf,
    guid: [u8; 16],
    stop: Arc<AtomicBool>,
}

impl Run {
    pub fn start(data_dir: &Path, ask: &Ask) -> Result<(Run, Extra)> {
        let dir = data_dir.join(DIR);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let token = format!("{:016x}", rand::random::<u64>());
        write(&dir.join("run"), &token)?;
        let device = sudovda::Device::open()?;
        let run = Run { dir: dir.clone(), guid: guid(ask), stop: Arc::new(AtomicBool::new(false)) };
        let mut args = vec!["beside".to_string(), "--dir".into(), dir.display().to_string(), "--token".into(), token.clone()];
        if ask.left {
            args.push("--left".into());
        }
        agent::launch(data_dir, &args)?;
        // Sans relevé, les fenêtres ne pourraient pas revenir : l'écran attend.
        if let Err(e) = run.wait("noted", NOTE_WAIT) {
            let _ = run.end();
            return Err(e);
        }
        let m = ask.mode;
        let c = device.add(run.guid, SLOT, m.width, m.height, m.refresh)?;
        run.keep_alive(device, token);
        let created = Created { luid_low: c.adapter_luid_low, luid_high: c.adapter_luid_high, target: c.target_id };
        let placed = write(&dir.join("screen"), &Placement { created, mode: m, x: 0, y: 0 }.to_arg()).and_then(|()| run.wait("placed", PLACE_WAIT));
        let v = match placed {
            Ok(v) => v,
            Err(e) => {
                let _ = run.end();
                return Err(e);
            }
        };
        let n = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
        let gdi_name = v["gdi_name"].as_str().unwrap_or_default().to_string();
        Ok((run, Extra { gdi_name, mode: Mode { width: n("width"), height: n("height"), refresh: n("refresh") } }))
    }

    /// Le pilote retire ses écrans après 3 s sans signe de vie, l'agent s'en va après 15.
    fn keep_alive(&self, device: sudovda::Device, token: String) {
        let (stop, run) = (self.stop.clone(), self.dir.join("run"));
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                let _ = device.ping();
                let _ = write(&run, &token);
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }

    fn wait(&self, step: &str, within: Duration) -> Result<Value> {
        let deadline = Instant::now() + within;
        loop {
            if let Some(v) = std::fs::read(self.dir.join(step)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
                match v["error"].as_str() {
                    Some(e) => bail!("écran en plus : {e}"),
                    None => return Ok(v),
                }
            }
            if Instant::now() > deadline {
                bail!("écran en plus : l'agent d'affichage n'a pas répondu ({step})");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Les fenêtres reviennent, puis l'écran s'en va.
    pub fn leave(self) -> Result<()> {
        let left = write(&self.dir.join("leave"), "").and_then(|()| self.wait("left", LEAVE_WAIT));
        match &left {
            Ok(v) => tracing::info!("écran en plus : {} fenêtre(s) remise(s) à leur place", v["windows"].as_u64().unwrap_or(0)),
            Err(e) => tracing::warn!("{e:#} ; l'écran est retiré quand même"),
        }
        self.end()
    }

    /// L'agent finit seul : il lui reste à remettre les fenêtres que le retrait déplace.
    fn end(&self) -> Result<()> {
        self.stop.store(true, Ordering::SeqCst);
        sudovda::Device::open()?.remove(self.guid)
    }
}

/// `display-agent beside` : dans la session de l'écran.
pub fn run_agent(dir: &Path, token: &str, left: bool) -> Result<()> {
    // Les places se lisent et s'écrivent en pixels, quelle que soit l'échelle de chaque écran.
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let run = dir.join("run");
    let ours = || {
        let fresh = run.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|a| a < STALE);
        fresh && std::fs::read_to_string(&run).is_ok_and(|t| t.trim() == token)
    };
    let mut desk = places::windows::Session;
    let before = desk.windows();
    write(&dir.join("noted"), "{}")?;

    let deadline = Instant::now() + Duration::from_secs(10);
    let screen = loop {
        if let Ok(text) = std::fs::read_to_string(dir.join("screen")) {
            break Placement::parse(&text)?;
        }
        if Instant::now() > deadline || !ours() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    let placed = topology::add_beside(&screen, left);
    let (name, area) = match placed {
        Ok((name, area, refresh)) => {
            write(&dir.join("placed"), &json!({ "gdi_name": name, "width": area.w, "height": area.h, "refresh": refresh, "x": area.x, "y": area.y }).to_string())?;
            (name, area)
        }
        Err(e) => {
            write(&dir.join("placed"), &json!({ "error": format!("{e:#}") }).to_string())?;
            places::settle(&mut desk, &before);
            return Ok(());
        }
    };
    places::settle(&mut desk, &before);

    // La dernière place de chaque fenêtre hors de cet écran, une fois par seconde.
    let mut homes: Places = before;
    let mut noted = Instant::now() - Duration::from_secs(1);
    while ours() && !dir.join("leave").exists() {
        if noted.elapsed() >= Duration::from_secs(1) {
            let now = desk.windows();
            homes.retain(|id, _| now.contains_key(id));
            homes.extend(now.into_iter().filter(|(_, p)| !area.holds(p.rect.center())));
            noted = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let others: Vec<Rect> = desk.screens().into_iter().filter(|s| *s != area).collect();
    let windows = places::next_to(area, &others).map_or(0, |next| places::bring_back(&mut desk, area, &homes, next));
    let before = desk.windows();
    write(&dir.join("left"), &json!({ "windows": windows }).to_string())?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while topology::is_active(&name) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    places::settle(&mut desk, &before);
    Ok(())
}

/// Un agent resté d'un Admin arrêté d'un coup n'a plus rien à faire.
pub fn forget(data_dir: &Path) -> Result<()> {
    let dir = data_dir.join(DIR);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("retrait de {}", dir.display()))?;
    }
    Ok(())
}
