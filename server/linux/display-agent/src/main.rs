// kybernow-display : écrans de KyberNow Station pour Linux (bureau GNOME,
// docs/station-linux.md), pilotés par Admin (`display/linux.rs`).
//
// Même protocole que l'agent du Mac (server/macos/display-agent) : une
// requête JSON par ligne sur l'entrée standard, une réponse JSON par ligne
// sur la sortie, {"ok": true, ...} ou {"ok": false, "error": "..."}.
//
//   create     {"slot", "width", "height", "refresh", "hidpi"}  → {"id"}
//   remove     {"slot"}
//   isolate    {"screens": [{"id", "x", "y", "width", "height", "refresh", "hidpi"}], "keep_others"}
//              → {"screens": [{"id", "width", "height", "refresh", "x", "y"} | null], "disabled_others"}
//   restore    rend la disposition des écrans de l'ordinateur
//   state      {"ids"} → {"modes": [{"width", "height", "refresh"}], "displays", "others"}
//   set_mode   {"id", "width", "height", "refresh", "hidpi"} → {"width", "height", "refresh"}
//   displays   → {"displays": [{"id", "x", "y", "width", "height", "refresh", "primary"}]}
//   extend     {"width", "height", "refresh", "hidpi", "left"} → {"id", "width", "height", "refresh"}
//              un écran en plus, à côté de ceux de l'ordinateur, qui restent (docs/ecran-en-plus.md)
//   retract    le retire
//   set_hdr    {"id", "on"} → {"supported", "before", "active"}
//   hdr        {"id"} → {"supported", "active"}
//   ping
//
// `kybernow-display text-field` : autre processus, lancé par kycontroller
// (`text_field.rs`).
//
// Trois familles de bureaux, choisies au démarrage
// (`KYBERNOW_DESKTOP=gnome|kde|sway|hyprland` pour forcer) : GNOME, par Mutter
// (`gnome.rs`), KDE Plasma, par KWin (`kde.rs`), et les bureaux wlroots,
// Sway et Hyprland, par leurs écrans sans tête (`wlroots.rs` ; Kyber les
// capture lui-même, `source = "wayland:NOM"`). Le reste est commun :
//
// - Écrans virtuels créés par le compositeur, capturés par PipeWire ; les
//   écrans de l'ordinateur capturés sans dialogue, seulement quand il n'y a
//   pas d'écran virtuel (partage depuis le PC, session sans écran virtuel).
// - Kyber lit la liste des écrans dans un fichier TOML que l'agent tient à
//   jour (`[[video_sources]]`, correctif Kyber Linux 0001) : identifiant,
//   flux PipeWire (son numéro de série), taille, place sur le bureau.
// - Disposition temporaire pendant la session : seuls les écrans virtuels
//   restent sur le bureau, le principal en premier, comme sous Windows ; les
//   écrans de l'ordinateur reviennent à la fin, avec la disposition d'avant.
//   Un écran virtuel n'apparaît parfois qu'avec le premier flux (GNOME) : la
//   disposition attend qu'il soit là (un fil à part).
//
// Filet de sécurité : les écrans virtuels vivent avec la connexion de cet
// agent au compositeur ; s'il s'arrête, le compositeur les retire et revient
// à la disposition enregistrée de l'utilisateur.


mod curtain;
mod gnome;
mod kde;
mod text_field;
mod wlroots;

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zbus::zvariant::OwnedObjectPath;

/// Identifiant Kyber d'un écran virtuel : 101 pour le principal, 102…
const VIRTUAL_ID_BASE: u32 = 101;
/// Écrans virtuels au plus (comme sous Windows et sur Mac).
const MAX_SCREENS: usize = 4;
/// Le rang de l'écran en plus : seulement quand aucune session n'a ses écrans.
const EXTRA_SLOT: usize = MAX_SCREENS - 1;
/// Dès cette largeur, l'écran virtuel est à l'échelle 2 (interface lisible
/// sur un téléphone, une tablette ou un téléviseur 4K), comme sur Mac.
const HIDPI_FROM_WIDTH: u32 = 2048;

type Result<T> = std::result::Result<T, String>;

/// Un écran tel que le bureau le montre.
#[derive(Clone, Debug, Default)]
pub struct Mon {
    /// Connecteur (« HDMI-A-1 », « Meta-0 », « KyberNow-1 »).
    pub connector: String,
    /// Écran virtuel de la Station.
    pub virt: bool,
    /// Sur le bureau en ce moment.
    pub enabled: bool,
    /// Place, dans les unités du bureau.
    pub x: i32,
    pub y: i32,
    /// Mode courant, en pixels.
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    pub scale: f64,
    /// Rotation sous GNOME (1 et 3 : à la verticale) ; 0 ailleurs, où une
    /// disposition n'y touche pas.
    pub turn: u32,
    pub primary: bool,
    /// Échelles que le bureau accepte pour ce mode.
    pub scales: Vec<f64>,
}

/// Un écran dans une disposition à appliquer.
#[derive(Clone, Debug)]
pub struct Place {
    pub connector: String,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub turn: u32,
    pub primary: bool,
}

/// Comment rendre une capture : session de Mutter, flux de KWin, ou sortie
/// d'un bureau wlroots (que Kyber capture lui-même, par son nom).
#[derive(PartialEq)]
pub enum CastKey {
    Mutter(OwnedObjectPath),
    Kde(u32),
    Wlr { name: String, headless: bool },
}

/// Une capture du compositeur et son flux PipeWire.
pub struct Cast {
    pub key: CastKey,
    pub node: u32,
    /// Numéro de série PipeWire du nœud, pour `pipewiresrc target-object`.
    pub serial: String,
}

/// Création des écrans et des captures (fil principal).
pub trait Recorder {
    /// Un écran virtuel ; son connecteur s'il est connu tout de suite.
    fn virtual_output(&mut self, slot: usize, width: u32, height: u32, hidpi: bool) -> Result<(Cast, Option<String>)>;
    fn monitor(&mut self, connector: &str) -> Result<Cast>;
    fn stop(&mut self, cast: &Cast);
    /// Lit les événements en attente du compositeur.
    fn pump(&mut self) {}
    /// Captures que le compositeur a fermées depuis le dernier appel (GNOME, KDE).
    fn lost(&mut self) -> Vec<CastKey> {
        Vec::new()
    }
    /// Change le mode d'un écran virtuel quand le compositeur le fait lui-même
    /// (wlroots) ; faux : c'est à la capture de le négocier (GNOME) ou à un
    /// nouvel écran (KDE).
    fn resize(&mut self, _cast: &Cast, _width: u32, _height: u32, _refresh: u32) -> Result<bool> {
        Ok(false)
    }
    /// Donne sa fréquence à un écran virtuel que le compositeur crée toujours
    /// à 60 Hz (KDE) ; rend la capture à lire, la même s'il n'y a rien à changer.
    fn set_refresh(&mut self, cast: Cast, _connector: Option<&str>, _width: u32, _height: u32, _refresh: u32) -> Cast {
        cast
    }
}

/// Lecture et disposition des écrans (fil principal et fil de la disposition).
pub trait Desk: Send + Sync {
    fn name(&self) -> &'static str;
    fn monitors(&self) -> Result<Vec<Mon>>;
    /// Places en pixels (sinon en points : pixels divisés par l'échelle).
    fn physical_units(&self) -> Result<bool>;
    /// Ces écrans, à ces places ; les autres quittent le bureau.
    fn apply(&self, places: &[Place]) -> Result<()>;
}

fn err<E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> String + '_ {
    move |e| format!("{what} : {e}")
}

fn log(msg: &str) {
    eprintln!("kybernow-display : {msg}");
}

/// Numéro de série PipeWire (`object.serial`) du nœud `node` : c'est lui
/// que `pipewiresrc` attend (`target-object`) ; l'identifiant que donne le
/// compositeur peut désigner un autre nœud une fois les identifiants
/// réutilisés. Lu par `pw-dump` ; sans lui, l'identifiant.
fn serial_of(node: u32) -> String {
    let out = std::process::Command::new("pw-dump").arg(node.to_string()).output();
    let serial = out.ok().and_then(|o| serde_json::from_slice::<Value>(&o.stdout).ok()).and_then(|v| {
        v.as_array()?.iter().find(|o| o["id"].as_u64() == Some(u64::from(node))).and_then(|o| {
            let s = &o["info"]["props"]["object.serial"];
            s.as_u64().map(|n| n.to_string()).or_else(|| s.as_str().map(str::to_string))
        })
    });
    serial.unwrap_or_else(|| {
        log(&format!("numéro de série du nœud PipeWire {node} introuvable (pw-dump) : identifiant gardé"));
        node.to_string()
    })
}

/// KWin n'a que trois tampons d'office : `resend-last` en garde un, l'encodeur
/// un autre quand il lit l'image sur la carte (DMA-BUF), et KWin saute une image
/// dès qu'il n'en a plus. Un quatrième lui est demandé dans ce cas seulement :
/// c'est Kyber qui le sait (correctif 0105), cette ligne le lui dit.
fn dmabuf_properties(kwin: bool) -> &'static str {
    if kwin { "dmabuf_properties = \"min-buffers=4\"\n" } else { "" }
}

struct Virtual {
    cast: Cast,
    width: u32,
    height: u32,
    refresh: u32,
    hidpi: bool,
    /// Place sur le bureau, une fois la disposition faite.
    place: (i32, i32),
}

struct Physical {
    id: u32,
    name: String,
    cast: Cast,
    width: u32,
    height: u32,
    place: (i32, i32),
}

#[derive(Clone)]
struct Beside {
    /// À gauche des écrans de l'ordinateur, sinon à droite.
    left: bool,
    /// Ceux qui étaient allumés avant son arrivée, et leur place.
    before: Vec<Mon>,
}

/// Disposition voulue pendant la session (écrans virtuels, dans l'ordre).
#[derive(Clone)]
struct Layout {
    screens: Vec<LayoutScreen>,
    keep_others: bool,
    /// L'écran en plus : les écrans de l'ordinateur gardent leur place, il se
    /// pose à côté.
    beside: Option<Beside>,
    /// Attendre que chaque écran virtuel soit à sa taille (changée par
    /// `set_mode`) : le bureau remet sinon son échelle en la changeant.
    sized: bool,
}

#[derive(Clone)]
struct LayoutScreen {
    slot: usize,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    hidpi: bool,
}

#[derive(Default)]
struct Shared {
    /// Disposition à appliquer dès que les écrans virtuels sont là.
    pending: Option<Layout>,
    /// Numéro de la disposition en attente, changé à chaque nouvelle : le fil
    /// de la disposition n'efface que celle qu'il vient d'appliquer (STLIN-09).
    generation: u64,
    /// Disposition des écrans de l'ordinateur d'avant la session.
    saved: Option<Vec<Place>>,
    /// Connecteur de chaque écran virtuel (« Meta-0 », « KyberNow-1 »).
    connectors: [Option<String>; MAX_SCREENS],
    /// Place de chaque écran virtuel sur le bureau.
    places: [Option<(i32, i32)>; MAX_SCREENS],
    /// Le fichier des sources est à réécrire (places changées).
    dirty: bool,
}

impl Shared {
    /// Pose (ou retire) la disposition en attente, sous un nouveau numéro.
    fn set_pending(&mut self, layout: Option<Layout>) {
        self.pending = layout;
        self.generation = self.generation.wrapping_add(1);
    }
}

/// Essais du fil de la disposition pour une même disposition : après un échec,
/// le suivant attend de plus en plus (250 ms, puis le double à chaque fois,
/// 8 s au plus), et l'on abandonne après `LAYOUT_MAX_FAILURES` échecs (KDE
/// sans kscreen-doctor : quatre lignes de journal par seconde toute la
/// session, STLIN-09). Une nouvelle disposition repart de zéro.
const LAYOUT_MAX_FAILURES: u32 = 12;

#[derive(Default)]
struct LayoutTries {
    generation: u64,
    failures: u32,
    next: Option<Instant>,
}

impl LayoutTries {
    fn reset_for(&mut self, generation: u64) {
        if self.generation != generation {
            *self = LayoutTries { generation, ..Default::default() };
        }
    }

    /// Faut-il essayer maintenant ?
    fn due(&mut self, generation: u64, now: Instant) -> bool {
        self.reset_for(generation);
        self.failures < LAYOUT_MAX_FAILURES && self.next.is_none_or(|t| now >= t)
    }

    /// Note un échec ; rend la ligne à journaliser (pas à chaque fois).
    fn failed(&mut self, generation: u64, now: Instant, error: &str) -> Option<String> {
        self.reset_for(generation);
        self.failures += 1;
        let wait = Duration::from_millis(250u64 << self.failures.min(5)).min(Duration::from_secs(8));
        self.next = Some(now + wait);
        if self.failures >= LAYOUT_MAX_FAILURES {
            Some(format!("disposition : {error} ; abandon après {} essais", self.failures))
        } else if self.failures == 1 || self.failures.is_power_of_two() {
            Some(format!("disposition : {error} (essai {})", self.failures))
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Gnome,
    Kde,
    Wlr(wlroots::Flavor),
}

fn new_desk(kind: Kind) -> Result<Arc<dyn Desk>> {
    Ok(match kind {
        Kind::Gnome => Arc::new(gnome::Gnome::new()?),
        Kind::Kde => Arc::new(kde::KdeDesk),
        Kind::Wlr(flavor) => Arc::new(wlroots::WlrDesk(flavor)),
    })
}

/// Le bureau : `KYBERNOW_DESKTOP` s'il le dit, sinon Sway ou Hyprland si la
/// session l'annonce, sinon GNOME si Mutter est là, sinon KDE si KWin donne
/// son protocole de capture.
fn detect() -> Result<(Kind, Box<dyn Recorder>)> {
    let wanted = std::env::var("KYBERNOW_DESKTOP").unwrap_or_default().to_lowercase();
    let wlr = match wanted.as_str() {
        "sway" => Some(wlroots::Flavor::Sway),
        "hyprland" => Some(wlroots::Flavor::Hyprland),
        "" => wlroots::present(),
        _ => None,
    };
    if let Some(flavor) = wlr {
        return Ok((Kind::Wlr(flavor), Box::new(wlroots::Wlr::new(flavor)?)));
    }
    if wanted != "kde" && (wanted == "gnome" || gnome::present()) {
        return Ok((Kind::Gnome, Box::new(gnome::Gnome::new()?.watching_closed()?)));
    }
    match kde::Kde::new() {
        Ok(k) => Ok((Kind::Kde, Box::new(k))),
        Err(e) if wanted == "kde" => Err(e),
        Err(e) => Err(format!("ni GNOME, ni KDE, ni Sway, ni Hyprland : pas d'écran virtuel ici ({e})")),
    }
}

/// `shown` (le nom que donne le bureau) désigne l'écran créé sous le nom `made`.
fn same_output(shown: &str, made: &str) -> bool {
    shown == made || shown.strip_suffix(made).is_some_and(|p| p.ends_with('-'))
}

/// Échelle la plus proche de `want` parmi celles que le bureau propose.
fn nearest_scale(scales: &[f64], want: f64) -> f64 {
    scales.iter().copied().min_by(|a, b| (a - want).abs().total_cmp(&(b - want).abs())).unwrap_or(1.0)
}

/// Ce qu'il faut ajouter aux places pour que la plus à gauche et la plus haute
/// soient en 0.
fn shift_to_origin(places: impl Iterator<Item = (i32, i32)>) -> (i32, i32) {
    let (mut min_x, mut min_y) = (i32::MAX, i32::MAX);
    for (x, y) in places {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
    }
    if min_x == i32::MAX { (0, 0) } else { (-min_x, -min_y) }
}

/// Un écran sur le bureau : place et taille dans ses unités, principal ou non.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    primary: bool,
}

/// La place d'un écran de taille `w` × `h` collé à gauche ou à droite des
/// `others` : contre le plus à gauche (ou à droite), centré sur lui en hauteur,
/// pour que le pointeur passe au milieu de l'un comme de l'autre.
fn beside(others: &[Area], w: i32, h: i32, left: bool) -> (i32, i32) {
    let edge = |o: &Area| if left { -o.x } else { o.x + o.w };
    let Some(far) = others.iter().map(edge).max() else { return (0, 0) };
    // Deux écrans l'un sur l'autre : à côté du principal.
    let next = others.iter().filter(|o| edge(o) == far).max_by_key(|o| o.primary);
    let y = next.map_or(0, |o| o.y + (o.h - h) / 2);
    (if left { -far - w } else { far }, y)
}

/// La disposition d'une session est tenue ce temps après un changement de taille.
const HOLD: Duration = Duration::from_secs(4);

/// Le temps au plus avant de reprendre une capture que le compositeur a fermée.
const LOST_CHECK: Duration = Duration::from_millis(500);
/// Et avant de redemander ce que le bureau refuse.
const TAKE_UP_EVERY: Duration = Duration::from_secs(1);

/// Temps laissé au bureau pour donner sa nouvelle taille à un écran. Ensuite,
/// la disposition s'applique à l'écran tel qu'il est.
const SIZE_WAIT: Duration = Duration::from_secs(8);

/// L'attente d'un écran à sa nouvelle taille, une fois par disposition.
#[derive(Default)]
struct SizeWait(Option<(u64, Instant)>);

impl SizeWait {
    fn over(&mut self, generation: u64, now: Instant) -> bool {
        let since = self.0.filter(|(g, _)| *g == generation).map_or(now, |(_, t)| t);
        self.0 = Some((generation, since));
        now.duration_since(since) >= SIZE_WAIT
    }
}

/// Le bureau a-t-il défait `layout` : un écran de l'ordinateur rallumé, ou
/// l'échelle d'un écran virtuel perdue ?
fn undone(layout: &Layout, connectors: &[Option<String>], mons: &[Mon]) -> bool {
    let lit = !layout.keep_others && mons.iter().any(|m| !m.virt && m.enabled);
    lit || layout.screens.iter().any(|ls| {
        let connector = connectors[ls.slot].as_deref();
        mons.iter().any(|m| {
            Some(m.connector.as_str()) == connector && (m.scale - nearest_scale(&m.scales, if ls.hidpi { 2.0 } else { 1.0 })).abs() > 0.01
        })
    })
}

/// Chaque écran virtuel de `layout` a-t-il la taille demandée ? GNOME la
/// change quand la capture de Kyber la redemande.
fn at_their_size(layout: &Layout, connectors: &[Option<String>], virtuals: &[&Mon]) -> bool {
    layout.screens.iter().all(|ls| {
        let connector = connectors[ls.slot].as_deref();
        virtuals.iter().any(|m| Some(m.connector.as_str()) == connector && m.enabled && (m.width, m.height) == (ls.width, ls.height))
    })
}

/// Applique `layout` si tous ses écrans virtuels sont sur le bureau. Rend
/// vrai une fois appliquée.
fn apply_layout(desk: &dyn Desk, shared: &Mutex<Shared>, layout: &Layout) -> Result<bool> {
    // Aucun écran virtuel en place : rien à disposer (sous KDE, une
    // disposition vide désactiverait tous les écrans).
    if layout.screens.is_empty() {
        return Ok(true);
    }
    let mons = desk.monitors()?;
    let physical = desk.physical_units()?;
    let mut sh = shared.lock().unwrap();
    // Connecteurs des écrans virtuels : ceux déjà connus, puis les nouveaux
    // par taille, dans l'ordre des rangs (GNOME les nomme à leur arrivée).
    let virtuals: Vec<&Mon> = mons.iter().filter(|m| m.virt).collect();
    for ls in &layout.screens {
        let taken: Vec<String> = sh.connectors.iter().flatten().cloned().collect();
        // Nom connu à la création : celui du bureau peut porter un préfixe
        // (KWin de Plasma 6 : « Virtual-KyberNow-1 » pour « KyberNow-1 »).
        if let Some(known) = sh.connectors[ls.slot].clone()
            && let Some(m) = virtuals.iter().find(|m| same_output(&m.connector, &known))
        {
            sh.connectors[ls.slot] = Some(m.connector.clone());
            continue;
        }
        let found = virtuals.iter().find(|m| !taken.contains(&m.connector) && m.width == ls.width && m.height == ls.height);
        let found = found.or_else(|| virtuals.iter().find(|m| !taken.contains(&m.connector)));
        sh.connectors[ls.slot] = found.map(|m| m.connector.clone());
    }
    if layout.screens.iter().any(|ls| sh.connectors[ls.slot].is_none()) {
        return Ok(false);
    }
    if layout.sized && !at_their_size(layout, &sh.connectors, &virtuals) {
        return Ok(false);
    }
    let others: Vec<&Mon> = match &layout.beside {
        Some(b) if sh.places[layout.screens[0].slot].is_none() => b.before.iter().filter(|b| mons.iter().any(|m| m.connector == b.connector)).collect(),
        _ => mons.iter().filter(|m| !m.virt && m.enabled).collect(),
    };
    if sh.saved.is_none() {
        sh.saved = Some(
            others
                .iter()
                .map(|m| Place { connector: m.connector.clone(), x: m.x, y: m.y, scale: m.scale, turn: m.turn, primary: m.primary })
                .collect(),
        );
    }
    // Écrans virtuels : à leur place (pixels de l'appareil, ramenés en
    // points si le bureau compte en points), le principal en premier.
    let mut chosen = Vec::new();
    for ls in &layout.screens {
        let connector = sh.connectors[ls.slot].clone().unwrap();
        let monitor = virtuals.iter().find(|m| m.connector == connector).unwrap();
        let scale = nearest_scale(&monitor.scales, if ls.hidpi { 2.0 } else { 1.0 });
        chosen.push((ls, connector, scale));
    }
    // Une place en pixels se ramène à l'échelle de l'écran qu'elle touche
    // (à gauche ou au-dessus), sinon à la sienne.
    let to_units = |v: i32, own: f64, edge: &dyn Fn(&LayoutScreen) -> i32| -> i32 {
        if physical || v == 0 {
            return v;
        }
        let touching = chosen.iter().find(|(o, ..)| edge(o) == v).map_or(own, |c| c.2);
        (v as f64 / touching).round() as i32
    };
    let mut placed = Vec::new();
    for (ls, connector, scale) in &chosen {
        let x = to_units(ls.x, *scale, &|o: &LayoutScreen| o.x + o.width as i32);
        let y = to_units(ls.y, *scale, &|o: &LayoutScreen| o.y + o.height as i32);
        let width = if physical { ls.width as i32 } else { (ls.width as f64 / scale).round() as i32 };
        placed.push((ls.slot, connector.clone(), x, y, width, *scale));
    }
    if let Some(Beside { left, .. }) = layout.beside {
        let units = |px: u32, scale: f64| if physical { px as i32 } else { (f64::from(px) / scale).round() as i32 };
        let areas: Vec<Area> = others
            .iter()
            .map(|m| {
                let (w, h) = if m.turn % 2 == 1 { (m.height, m.width) } else { (m.width, m.height) };
                Area { x: m.x, y: m.y, w: units(w, m.scale), h: units(h, m.scale), primary: m.primary }
            })
            .collect();
        let (ls, connector, scale) = &chosen[0];
        let (x, y) = beside(&areas, units(ls.width, *scale), units(ls.height, *scale), left);
        let (dx, dy) = shift_to_origin(areas.iter().map(|a| (a.x, a.y)).chain([(x, y)]));
        let mut places: Vec<Place> =
            others.iter().map(|m| Place { connector: m.connector.clone(), x: m.x + dx, y: m.y + dy, scale: m.scale, turn: m.turn, primary: m.primary }).collect();
        places.push(Place { connector: connector.clone(), x: x + dx, y: y + dy, scale: *scale, turn: 0, primary: others.is_empty() });
        drop(sh);
        desk.apply(&places)?;
        let mut sh = shared.lock().unwrap();
        sh.places[ls.slot] = Some((x + dx, y + dy));
        sh.dirty = true;
        log(&format!("écran en plus posé à {} de {} écran(s)", if left { "gauche" } else { "droite" }, others.len()));
        return Ok(true);
    }
    // Le bureau commence en (0, 0) : Mutter refuse une place négative
    // (« Invalid logical monitor position »), que donne un écran de l'appareil
    // à gauche ou au-dessus du principal ; toute la disposition glisse d'autant.
    let (dx, dy) = shift_to_origin(placed.iter().map(|p| (p.2, p.3)));
    let mut places = Vec::new();
    let mut right = 0;
    for (i, (slot, connector, x, y, width, scale)) in placed.into_iter().enumerate() {
        let (x, y) = (x + dx, y + dy);
        right = right.max(x + width);
        sh.places[slot] = Some((x, y));
        places.push(Place { connector, x, y, scale, turn: 0, primary: i == 0 });
    }
    // Prêt de l'ordinateur : les écrans de l'ordinateur restent, à droite.
    if layout.keep_others {
        let left = others.iter().map(|m| m.x).min().unwrap_or(0);
        for m in &others {
            places.push(Place { connector: m.connector.clone(), x: right + m.x - left, y: m.y, scale: m.scale, turn: m.turn, primary: false });
        }
    }
    // Le verrou est rendu pendant l'application (D-Bus ou kscreen-doctor,
    // jusqu'à ~1 s) : les requêtes d'Admin n'attendent pas (STLIN-09).
    drop(sh);
    desk.apply(&places)?;
    shared.lock().unwrap().dirty = true;
    let kept = if layout.keep_others { others.len() } else { 0 };
    log(&format!("disposition de la session appliquée ({} écran(s) virtuel(s), {kept} de l'ordinateur gardé(s))", layout.screens.len()));
    Ok(true)
}

fn screens_file() -> PathBuf {
    if let Some(p) = std::env::var_os("KYBERNOW_SCREENS_FILE").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    // Chemin fixe, celui que kybernow-station-setup écrit dans les réglages
    // de Kyber : XDG_DATA_HOME n'est suivi nulle part (STLIN-19).
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".local/share/kybernow/station/kyber-screens.toml")
}

struct Wanted {
    width: u32,
    height: u32,
    refresh: u32,
    hidpi: bool,
    place: (i32, i32),
}

struct Owed {
    slot: usize,
    wanted: Wanted,
    /// Ce que l'app montre en attendant.
    curtain: curtain::Curtain,
}

/// GNOME refuse toute capture tant que la session est verrouillée.
fn refused(error: &str) -> bool {
    error.contains("Session creation inhibited")
}

struct Agent {
    recorder: Box<dyn Recorder>,
    desk: Arc<dyn Desk>,
    kind: Kind,
    virtuals: Vec<Option<Virtual>>,
    physicals: Vec<Physical>,
    shared: Arc<Mutex<Shared>>,
    file: PathBuf,
    /// La disposition de la session, à refaire quand un écran change de taille.
    layout: Option<Layout>,
    /// L'écran de rang [`EXTRA_SLOT`] est un écran en plus, pas celui d'une session.
    extra: bool,
    /// Les écrans d'une session que GNOME a fermés en se verrouillant : refaits
    /// au déverrouillage, sous le même numéro.
    owed: Vec<Owed>,
    /// Des écrans de l'ordinateur n'ont pas pu être capturés : à reprendre.
    missing: bool,
    tried: Instant,
    /// Images d'attente faites : chacune a son tube.
    curtains: u32,
}

impl Agent {
    fn new() -> Result<Self> {
        let (kind, recorder) = detect()?;
        Ok(Self {
            recorder,
            desk: new_desk(kind)?,
            kind,
            virtuals: (0..MAX_SCREENS).map(|_| None).collect(),
            physicals: Vec::new(),
            shared: Arc::new(Mutex::new(Shared::default())),
            file: screens_file(),
            layout: None,
            extra: false,
            owed: Vec::new(),
            missing: false,
            tried: Instant::now(),
            curtains: 0,
        })
    }

    /// Fil de la disposition : applique celle qui attend ses écrans.
    fn spawn_layout_thread(&self) -> Result<()> {
        let desk = new_desk(self.kind)?;
        let shared = Arc::clone(&self.shared);
        std::thread::spawn(move || {
            let mut tries = LayoutTries::default();
            // Après un changement de taille : la disposition à tenir, et jusqu'à quand.
            let mut held: Option<(Layout, u64, Instant)> = None;
            let mut hurry = false;
            let mut size_wait = SizeWait::default();
            loop {
                std::thread::sleep(Duration::from_millis(if hurry || held.is_some() { 40 } else { 250 }));
                let (mut pending, generation) = {
                    let sh = shared.lock().unwrap();
                    (sh.pending.clone(), sh.generation)
                };
                if let Some(layout) = pending.as_mut().filter(|l| l.sized)
                    && size_wait.over(generation, Instant::now())
                {
                    layout.sized = false;
                }
                hurry = pending.as_ref().is_some_and(|l| l.sized);
                // GNOME remet sa disposition quand un écran virtuel change de
                // taille, parfois après la nôtre : échelle perdue, écran de
                // l'ordinateur rallumé. La nôtre revient aussitôt.
                if held.as_ref().is_some_and(|(_, g, until)| *g != generation || Instant::now() > *until) {
                    held = None;
                }
                if pending.is_none()
                    && let Some((layout, ..)) = &held
                    && desk.monitors().is_ok_and(|mons| undone(layout, &shared.lock().unwrap().connectors, &mons))
                    && let Err(e) = apply_layout(desk.as_ref(), &shared, layout)
                {
                    log(&format!("disposition remise après un changement de taille : {e}"));
                }
                let Some(layout) = pending else { continue };
                if !tries.due(generation, Instant::now()) {
                    continue;
                }
                match apply_layout(desk.as_ref(), &shared, &layout) {
                    Ok(true) => {
                        // Seulement si aucune disposition plus récente n'a été posée entre-temps.
                        let mut sh = shared.lock().unwrap();
                        if sh.generation == generation {
                            sh.pending = None;
                            if layout.sized {
                                held = Some((layout, generation, Instant::now() + HOLD));
                            }
                        }
                    }
                    Ok(false) => {}
                    Err(e) => {
                        if let Some(line) = tries.failed(generation, Instant::now(), &e) {
                            log(&line);
                        }
                    }
                }
            }
        });
        Ok(())
    }

    /// Une capture fermée par le compositeur revient sans attendre qu'Admin
    /// demande quelque chose : un partage ouvert depuis l'ordinateur continue.
    fn keep_captures(&mut self) {
        self.recorder.pump();
        self.forget_lost();
        self.take_up_again();
        // La place d'un écran en plus n'est connue qu'une fois la disposition appliquée.
        self.sync_places();
    }

    fn handle(&mut self, req: &Value) -> Result<Value> {
        self.keep_captures();
        match req["cmd"].as_str() {
            Some("create") => self.create(req),
            Some("remove") => {
                let slot = uint(req, "slot")? as usize;
                self.remove(slot);
                Ok(json!({}))
            }
            Some("isolate") => self.isolate(req),
            Some("restore") => Ok(self.restore()),
            Some("extend") => self.extend(req),
            Some("retract") => {
                self.retract();
                Ok(json!({}))
            }
            Some("state") => self.state(req),
            Some("set_mode") => self.set_mode(req),
            Some("displays") => Ok(json!({ "displays": self.physical_displays()? })),
            Some("set_hdr") => Ok(json!({ "supported": false, "before": false, "active": false })),
            Some("hdr") => Ok(json!({ "supported": false, "active": false })),
            Some("ping") => {
                self.ensure_sources()?;
                Ok(json!({ "desktop": self.desk.name() }))
            }
            _ => Err("requête inconnue".into()),
        }
    }

    fn create(&mut self, req: &Value) -> Result<Value> {
        let slot = uint(req, "slot")? as usize;
        if slot >= MAX_SCREENS {
            return Err(format!("rang d'écran hors limites : {slot}"));
        }
        let (width, height, refresh) = (uint(req, "width")?, uint(req, "height")?, uint(req, "refresh")?);
        let hidpi = req["hidpi"].as_bool().unwrap_or(width >= HIDPI_FROM_WIDTH);
        // Une session prend les écrans : l'écran en plus s'en va d'abord.
        self.retract();
        self.remove_virtual(slot);
        // Les écrans de l'ordinateur ne sont plus capturés pendant la session.
        self.stop_physicals();
        match self.add_virtual(slot, width, height, refresh, hidpi) {
            // Connexion à un ordinateur déjà verrouillé : dû lui aussi.
            Err(e) if refused(&e) => {
                self.owe(slot, Wanted { width, height, refresh, hidpi, place: (0, 0) });
                self.write_sources();
                Ok(json!({ "id": VIRTUAL_ID_BASE + slot as u32 }))
            }
            made => made,
        }
    }

    /// Un écran de plus à côté de ceux de l'ordinateur, qui restent allumés et
    /// capturés : un partage ouvert depuis l'ordinateur continue.
    fn extend(&mut self, req: &Value) -> Result<Value> {
        let (width, height, refresh) = (uint(req, "width")?, uint(req, "height")?, uint(req, "refresh")?);
        let hidpi = req["hidpi"].as_bool().unwrap_or(width >= HIDPI_FROM_WIDTH);
        self.retract();
        if self.in_session() {
            return Err("une session a déjà pris les écrans".into());
        }
        // À l'arrivée d'un écran, GNOME peut reprendre une disposition passée
        // (celle d'une session, écrans de l'ordinateur éteints) : celle d'avant compte.
        let before: Vec<Mon> = self.desk.monitors()?.into_iter().filter(|m| !m.virt && m.enabled).collect();
        let made = self.add_virtual(EXTRA_SLOT, width, height, refresh, hidpi)?;
        self.extra = true;
        let screen = LayoutScreen { slot: EXTRA_SLOT, width, height, x: 0, y: 0, hidpi };
        // GNOME ne montre l'écran qu'avec son premier flux : le fil de la disposition l'attend.
        let layout = Layout { screens: vec![screen], keep_others: true, beside: Some(Beside { left: req["left"].as_bool().unwrap_or(false), before }), sized: false };
        self.layout = Some(layout.clone());
        self.shared.lock().unwrap().set_pending(Some(layout));
        self.write_sources();
        Ok(json!({ "id": made["id"], "width": width, "height": height, "refresh": refresh }))
    }

    /// Le bureau range les fenêtres lui-même : sous Wayland, aucun programme ne place celles des autres.
    fn retract(&mut self) {
        if std::mem::take(&mut self.extra) {
            self.remove(EXTRA_SLOT);
        }
    }

    /// Une session a ses écrans virtuels ; l'écran en plus n'en est pas un.
    fn in_session(&self) -> bool {
        !self.owed.is_empty() || self.virtuals.iter().enumerate().any(|(slot, v)| v.is_some() && !(self.extra && slot == EXTRA_SLOT))
    }

    fn add_virtual(&mut self, slot: usize, width: u32, height: u32, refresh: u32, hidpi: bool) -> Result<Value> {
        let (cast, connector) = match self.recorder.virtual_output(slot, width, height, hidpi) {
            Ok(made) => made,
            Err(e) => {
                // Kyber garde les écrans de l'ordinateur s'il n'y a pas
                // d'autre écran virtuel.
                if !refused(&e) && self.virtuals.iter().all(Option::is_none) {
                    let _ = self.ensure_sources();
                }
                return Err(e);
            }
        };
        let cast = self.recorder.set_refresh(cast, connector.as_deref(), width, height, refresh);
        let capture = match &cast.key {
            CastKey::Wlr { name, .. } => format!("sortie {name}, capturée par Kyber"),
            _ => format!("flux PipeWire {} (série {})", cast.node, cast.serial),
        };
        log(&format!("écran virtuel {} ({}) : {width} × {height} à {refresh} Hz, {capture}", slot + 1, self.desk.name()));
        self.shared.lock().unwrap().connectors[slot] = connector;
        self.virtuals[slot] = Some(Virtual { cast, width, height, refresh, hidpi, place: (0, 0) });
        self.write_sources();
        Ok(json!({ "id": VIRTUAL_ID_BASE + slot as u32 }))
    }

    fn remove_virtual(&mut self, slot: usize) {
        self.owed.retain(|o| o.slot != slot);
        if let Some(v) = self.virtuals.get_mut(slot).and_then(Option::take) {
            self.recorder.stop(&v.cast);
            let mut sh = self.shared.lock().unwrap();
            sh.connectors[slot] = None;
            sh.places[slot] = None;
        }
    }

    fn remove(&mut self, slot: usize) {
        self.remove_virtual(slot);
        if self.virtuals.iter().all(Option::is_none) && self.owed.is_empty() {
            let _ = self.restore();
        } else {
            self.write_sources();
        }
    }

    fn isolate(&mut self, req: &Value) -> Result<Value> {
        let keep_others = req["keep_others"].as_bool().unwrap_or(false);
        let mut screens = Vec::new();
        let mut placed = Vec::new();
        for s in req["screens"].as_array().cloned().unwrap_or_default() {
            let id = uint(&s, "id")?;
            let Some(slot) = id.checked_sub(VIRTUAL_ID_BASE).map(|s| s as usize).filter(|s| *s < MAX_SCREENS) else {
                placed.push(Value::Null);
                continue;
            };
            let (x, y) = (s["x"].as_i64().unwrap_or(0) as i32, s["y"].as_i64().unwrap_or(0) as i32);
            let there = self.virtuals[slot].as_ref().map(|v| (v.width, v.height, v.refresh, v.hidpi));
            let owed = self.owed.iter_mut().find(|o| o.slot == slot).map(|o| {
                o.wanted.place = (x, y);
                (o.wanted.width, o.wanted.height, o.wanted.refresh, o.wanted.hidpi)
            });
            let Some((width, height, refresh, hidpi)) = there.or(owed) else {
                placed.push(Value::Null);
                continue;
            };
            screens.push(LayoutScreen { slot, width, height, x, y, hidpi });
            placed.push(json!({ "id": id, "width": width, "height": height, "refresh": refresh, "x": x, "y": y }));
        }
        let layout = Layout { screens, keep_others, beside: None, sized: false };
        self.layout = Some(layout.clone());
        // Compté avant la disposition, qui les retire du bureau.
        let disabled = if keep_others { 0 } else { self.physical_count() };
        // Déjà visibles : tout de suite ; sinon, dès qu'ils apparaissent.
        match apply_layout(self.desk.as_ref(), &self.shared, &layout) {
            Ok(true) => self.shared.lock().unwrap().set_pending(None),
            Ok(false) => self.shared.lock().unwrap().set_pending(Some(layout)),
            Err(e) => {
                log(&format!("disposition : {e}"));
                self.shared.lock().unwrap().set_pending(Some(layout));
            }
        }
        self.sync_places();
        Ok(json!({ "screens": placed, "disabled_others": disabled }))
    }

    fn restore(&mut self) -> Value {
        self.layout = None;
        let saved = {
            let mut sh = self.shared.lock().unwrap();
            sh.set_pending(None);
            sh.saved.take()
        };
        if let Some(saved) = saved
            && let Err(e) = self.desk.apply(&saved)
        {
            log(&format!("disposition d'avant la session : {e}"));
        }
        if self.virtuals.iter().all(Option::is_none) {
            // Sans session, Kyber capture les écrans de l'ordinateur.
            if let Err(e) = self.ensure_sources() {
                log(&format!("écrans de l'ordinateur : {e}"));
            }
        }
        json!({ "exit": false })
    }

    fn state(&mut self, req: &Value) -> Result<Value> {
        self.sync_places();
        let mons = self.desk.monitors()?;
        let sh = self.shared.lock().unwrap();
        let modes: Vec<Value> = req["ids"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|id| {
                let id = id.as_u64().unwrap_or(0) as u32;
                let slot = id.wrapping_sub(VIRTUAL_ID_BASE) as usize;
                let Some(v) = self.virtuals.get(slot).and_then(Option::as_ref) else {
                    // Verrouillé : il revient avec le même mode, Admin n'a rien à réparer.
                    let o = self.owed.iter().find(|o| o.slot == slot).map(|o| &o.wanted);
                    return o.map_or(json!({ "width": 0, "height": 0, "refresh": 0 }), |o| json!({ "width": o.width, "height": o.height, "refresh": o.refresh }));
                };
                // Pas encore sur le bureau (pas de flux) : le mode demandé.
                let shown = sh.connectors[slot].as_ref().and_then(|c| mons.iter().find(|m| same_output(&m.connector, c) && m.enabled));
                match shown {
                    Some(m) => json!({ "width": m.width, "height": m.height, "refresh": m.refresh }),
                    None => json!({ "width": v.width, "height": v.height, "refresh": v.refresh }),
                }
            })
            .collect();
        let displays = mons.iter().filter(|m| m.enabled).count();
        let others = mons.iter().filter(|m| m.enabled && !m.virt).count();
        // Disposition en attente : les écrans de l'ordinateur s'éteindront
        // avec elle, Admin n'a rien à réparer.
        let others = if sh.pending.is_some() || !self.owed.is_empty() { 0 } else { others };
        Ok(json!({ "modes": modes, "displays": displays, "others": others }))
    }

    fn set_mode(&mut self, req: &Value) -> Result<Value> {
        let id = uint(req, "id")?;
        let slot = id.wrapping_sub(VIRTUAL_ID_BASE) as usize;
        let (width, height, refresh) = (uint(req, "width")?, uint(req, "height")?, uint(req, "refresh")?);
        let hidpi = req["hidpi"].as_bool();
        if self.kind == Kind::Kde {
            // KWin fixe la taille d'un écran virtuel à sa création : un
            // nouvel écran, au même rang, à la nouvelle taille.
            let hidpi = hidpi.or(self.virtuals.get(slot).and_then(Option::as_ref).map(|v| v.hidpi)).unwrap_or(width >= HIDPI_FROM_WIDTH);
            self.create(&json!({ "slot": slot, "width": width, "height": height, "refresh": refresh, "hidpi": hidpi }))?;
            return Ok(json!({ "width": width, "height": height, "refresh": refresh }));
        }
        // Verrouillé : il reviendra à cette taille.
        if let Some(o) = self.owed.iter_mut().find(|o| o.slot == slot) {
            let hidpi = hidpi.unwrap_or(o.wanted.hidpi);
            (o.wanted.width, o.wanted.height, o.wanted.refresh, o.wanted.hidpi) = (width, height, refresh, hidpi);
            if let Some(ls) = self.layout.as_mut().and_then(|l| l.screens.iter_mut().find(|ls| ls.slot == slot)) {
                (ls.width, ls.height, ls.hidpi) = (width, height, hidpi);
            }
            self.write_sources();
            return Ok(json!({ "width": width, "height": height, "refresh": refresh }));
        }
        let v = self.virtuals.get_mut(slot).and_then(Option::as_mut).ok_or("écran virtuel inconnu")?;
        // Sway, Hyprland : le compositeur change le mode lui-même.
        self.recorder.resize(&v.cast, width, height, refresh)?;
        // GNOME : la taille d'un écran virtuel est celle que la capture
        // négocie : la nouvelle taille va au fichier des sources, que Kyber
        // relit (son flux suivant la demande, et GNOME suit).
        v.width = width;
        v.height = height;
        v.refresh = refresh;
        if let Some(h) = hidpi {
            v.hidpi = h;
        }
        let hidpi = v.hidpi;
        self.write_sources();
        // Échelle, place et écrans éteints : remis dès que la taille y est.
        if let Some(layout) = self.layout.as_mut() {
            if let Some(ls) = layout.screens.iter_mut().find(|ls| ls.slot == slot) {
                (ls.width, ls.height, ls.hidpi) = (width, height, hidpi);
            }
            let layout = Layout { sized: true, ..layout.clone() };
            self.shared.lock().unwrap().set_pending(Some(layout));
        }
        Ok(json!({ "width": width, "height": height, "refresh": refresh }))
    }

    fn physical_count(&self) -> usize {
        self.desk.monitors().map(|m| m.iter().filter(|m| m.enabled && !m.virt).count()).unwrap_or(0)
    }

    /// Écrans de l'ordinateur allumés, en pixels de leur mode, places dans
    /// les unités du bureau.
    fn physical_displays(&self) -> Result<Vec<Value>> {
        let mons = self.desk.monitors()?;
        let mut connectors: Vec<&str> = mons.iter().filter(|m| !m.virt).map(|m| m.connector.as_str()).collect();
        connectors.sort();
        Ok(mons
            .iter()
            .filter(|m| m.enabled && !m.virt)
            .map(|m| {
                let id = 1 + connectors.iter().position(|c| *c == m.connector).unwrap_or(0) as u32;
                json!({ "id": id, "name": m.connector, "x": m.x, "y": m.y, "width": m.width, "height": m.height,
                        "refresh": m.refresh, "primary": m.primary,
                        "listed_width": (m.width as f64 / m.scale).round() as i32,
                        "listed_height": (m.height as f64 / m.scale).round() as i32 })
            })
            .collect())
    }

    /// Sans écran virtuel : les écrans de l'ordinateur, capturés pour Kyber
    /// (une capture par écran), le fichier des sources à jour.
    fn ensure_sources(&mut self) -> Result<()> {
        if self.in_session() {
            self.write_sources();
            return Ok(());
        }
        let displays = self.physical_displays()?;
        let same = displays.len() == self.physicals.len()
            && displays.iter().zip(&self.physicals).all(|(d, p)| {
                d["name"].as_str() == Some(p.name.as_str())
                    && d["width"].as_u64() == Some(p.width as u64)
                    && d["height"].as_u64() == Some(p.height as u64)
            });
        if same {
            // Seule la place a pu changer (un écran en plus à gauche les fait glisser) : les captures continuent.
            for (d, p) in displays.iter().zip(&mut self.physicals) {
                p.place = (d["x"].as_i64().unwrap_or(0) as i32, d["y"].as_i64().unwrap_or(0) as i32);
            }
        } else {
            self.stop_physicals();
            let mut missed = false;
            for d in &displays {
                let name = d["name"].as_str().unwrap_or_default().to_string();
                // Un écran qui vient d'être rallumé (fin de session) peut ne
                // pas être encore revenu chez le compositeur (KWin) : on
                // réessaie un instant.
                let mut cast = self.recorder.monitor(&name);
                // Déjà refusée (ordinateur verrouillé) : une fois par tour suffit.
                for _ in 0..if self.missing { 0 } else { 6 } {
                    if cast.as_ref().map_or_else(|e| refused(e), |_| true) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    self.recorder.pump();
                    cast = self.recorder.monitor(&name);
                }
                match cast {
                    Ok(cast) => self.physicals.push(Physical {
                        id: d["id"].as_u64().unwrap_or(1) as u32,
                        name,
                        cast,
                        width: d["width"].as_u64().unwrap_or(0) as u32,
                        height: d["height"].as_u64().unwrap_or(0) as u32,
                        place: (d["x"].as_i64().unwrap_or(0) as i32, d["y"].as_i64().unwrap_or(0) as i32),
                    }),
                    Err(e) => {
                        if !self.missing {
                            log(&format!("capture de l'écran {name} : {e}"));
                        }
                        missed = true;
                    }
                }
            }
            self.missing = missed;
        }
        self.write_sources();
        Ok(())
    }

    /// Captures fermées par le compositeur (STLIN-11) : retirées, pour que
    /// la liste de Kyber ne les garde pas ; celles de l'ordinateur sont
    /// refaites par `ensure_sources`, un écran virtuel perdu est retiré.
    fn forget_lost(&mut self) {
        let lost = self.recorder.lost();
        if lost.is_empty() {
            return;
        }
        let before = self.physicals.len();
        self.physicals.retain(|p| !lost.contains(&p.cast.key));
        let mut gone = before - self.physicals.len();
        // Ordinateur verrouillé : GNOME ferme aussi les écrans virtuels. L'écran
        // en plus s'en va, comme s'il avait été arrêté ; ceux d'une session reviendront.
        let extra_lost = self.extra && self.virtuals[EXTRA_SLOT].as_ref().is_some_and(|v| lost.contains(&v.cast.key));
        if self.kind != Kind::Gnome {
            for v in self.virtuals.iter_mut() {
                if v.as_ref().is_some_and(|v| lost.contains(&v.cast.key)) {
                    *v = None;
                    gone += 1;
                }
            }
        } else if extra_lost {
            gone += 1;
        } else {
            for slot in 0..self.virtuals.len() {
                if self.virtuals[slot].as_ref().is_some_and(|v| lost.contains(&v.cast.key))
                    && let Some(v) = self.virtuals[slot].take()
                {
                    self.owe(slot, Wanted { width: v.width, height: v.height, refresh: v.refresh, hidpi: v.hidpi, place: v.place });
                    gone += 1;
                }
            }
        }
        log(&format!("{gone} capture(s) fermée(s) par le compositeur"));
        if extra_lost {
            return self.retract();
        }
        if let Err(e) = self.ensure_sources() {
            log(&format!("écrans de l'ordinateur : {e}"));
        }
    }

    fn owe(&mut self, slot: usize, wanted: Wanted) {
        {
            let mut sh = self.shared.lock().unwrap();
            (sh.connectors[slot], sh.places[slot]) = (None, None);
        }
        self.curtains += 1;
        match curtain::Curtain::new(self.file.with_file_name(format!("{}{slot}-{}", curtain::NAME, self.curtains))) {
            Ok(curtain) => self.owed.push(Owed { slot, wanted, curtain }),
            Err(e) => log(&format!("image d'attente : {e}")),
        }
    }

    /// Ordinateur verrouillé : GNOME refuse toute capture jusqu'au
    /// déverrouillage. Redemandée chaque seconde.
    fn take_up_again(&mut self) {
        if (self.owed.is_empty() && !self.missing) || self.tried.elapsed() < TAKE_UP_EVERY {
            return;
        }
        self.tried = Instant::now();
        if self.owed.is_empty() {
            if !self.in_session() {
                let _ = self.ensure_sources();
            }
            return;
        }
        let (mut back, mut waiting) = (Vec::new(), Vec::new());
        for o in std::mem::take(&mut self.owed) {
            let w = &o.wanted;
            match self.recorder.virtual_output(o.slot, w.width, w.height, w.hidpi) {
                Ok((cast, connector)) => {
                    self.shared.lock().unwrap().connectors[o.slot] = connector;
                    self.virtuals[o.slot] = Some(Virtual { cast, width: w.width, height: w.height, refresh: w.refresh, hidpi: w.hidpi, place: w.place });
                    back.push(o);
                }
                Err(_) => waiting.push(o),
            }
        }
        self.owed = waiting;
        if back.is_empty() {
            return;
        }
        log(&format!("{} écran(s) de la session revenu(s)", back.len()));
        let layout = self.layout.clone();
        self.shared.lock().unwrap().set_pending(layout);
        // La vraie source d'abord : l'app la reprend dès que l'image d'attente s'arrête.
        self.write_sources();
        drop(back);
    }

    fn stop_physicals(&mut self) {
        for p in std::mem::take(&mut self.physicals) {
            self.recorder.stop(&p.cast);
        }
    }

    /// Places des écrans virtuels vues par le fil de la disposition.
    fn sync_places(&mut self) {
        let (places, dirty) = {
            let mut sh = self.shared.lock().unwrap();
            let dirty = std::mem::take(&mut sh.dirty);
            (sh.places, dirty)
        };
        for (slot, place) in places.iter().enumerate() {
            if let (Some(v), Some(p)) = (self.virtuals[slot].as_mut(), place) {
                v.place = *p;
            }
        }
        if dirty {
            self.write_sources();
        }
    }

    /// Le fichier des sources de Kyber (correctif Kyber Linux 0001), écrit
    /// en entier puis renommé : Kyber ne lit jamais un fichier à moitié écrit.
    fn write_sources(&self) {
        let framerate = std::env::var("KYBERNOW_SCREEN_FRAMERATE").unwrap_or_else(|_| "0/1".into());
        let mut out = String::from("# Écrans de KyberNow Station (kybernow-display) : ne pas modifier.\n");
        // Sway, Hyprland : la sortie, capturée par Kyber (correctif 0013) ;
        // sinon le flux PipeWire du compositeur.
        let source = |cast: &Cast| match &cast.key {
            CastKey::Wlr { name, .. } => format!("wayland:{name}"),
            _ => format!("pipewiresrc target-object={} do-timestamp=true keepalive-time=1000 resend-last=true", cast.serial),
        };
        let mut entry = |id: u32, name: &str, source: &str, framerate: &str, w: u32, h: u32, place: (i32, i32)| {
            out.push_str(&format!(
                "\n[[video_sources]]\nid = {id}\nname = \"{name}\"\nsource = \"{source}\"\nwidth = {w}\nheight = {h}\nframerate = \"{framerate}\"\nformat = \"BGRx\"\nx = {}\ny = {}\n{}",
                place.0,
                place.1,
                dmabuf_properties(self.kind == Kind::Kde)
            ));
        };
        if !self.in_session() {
            for p in &self.physicals {
                entry(p.id, &p.name, &source(&p.cast), &framerate, p.width, p.height, p.place);
            }
        }
        let named = |slot: usize| if slot == 0 { "KyberNow".to_string() } else { format!("KyberNow {}", slot + 1) };
        for (slot, v) in self.virtuals.iter().enumerate() {
            if let Some(v) = v {
                entry(VIRTUAL_ID_BASE + slot as u32, &named(slot), &source(&v.cast), &framerate, v.width, v.height, v.place);
            }
        }
        for o in &self.owed {
            entry(VIRTUAL_ID_BASE + o.slot as u32, &named(o.slot), &o.curtain.source(), curtain::FRAMERATE, o.wanted.width, o.wanted.height, o.wanted.place);
        }
        let tmp = self.file.with_extension("toml.tmp");
        if let Some(dir) = self.file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let written = std::fs::write(&tmp, out).and_then(|()| std::fs::rename(&tmp, &self.file));
        if let Err(e) = written {
            log(&format!("fichier des écrans {} : {e}", self.file.display()));
        }
    }

    /// Admin s'est arrêté (fin de l'entrée standard) : tout est rendu.
    fn shutdown(&mut self) {
        for slot in 0..MAX_SCREENS {
            self.remove_virtual(slot);
        }
        let _ = self.restore();
        self.stop_physicals();
        let _ = std::fs::remove_file(&self.file);
    }
}

fn uint(v: &Value, key: &str) -> Result<u32> {
    v[key].as_u64().map(|n| n as u32).ok_or_else(|| format!("« {key} » manquant"))
}

/// SIGTERM, SIGINT et SIGHUP bloqués dans tous les fils (à appeler avant le
/// premier fil, connexions D-Bus comprises) puis attendus par un fil dédié :
/// `systemctl --user stop` (mise à jour, désinstallation, déconnexion) arrête
/// tout le groupe d'Admin, et l'agent doit rendre les écrans avant de partir
/// (sous Sway/Hyprland, sinon, les écrans de l'ordinateur restent éteints :
/// STLIN-04). Les programmes lancés par `Command` repartent avec un masque vide.
fn block_stop_signals() -> libc::sigset_t {
    // SAFETY: sigset_t initialisé par sigemptyset avant tout usage ; appels POSIX simples.
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::sigaddset(&mut set, sig);
        }
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        set
    }
}

/// Attend l'un des signaux d'arrêt (bloqués par `block_stop_signals`).
fn wait_stop_signal(set: &libc::sigset_t) -> i32 {
    let mut sig = 0;
    // SAFETY: `set` vient de block_stop_signals ; sigwait ne fait qu'attendre.
    unsafe { libc::sigwait(set, &mut sig) };
    sig
}

fn main() {
    // Le type du champ qui a le clavier, pour kycontroller : un processus à
    // part, sans écrans.
    if std::env::args().nth(1).as_deref() == Some("text-field") {
        if let Err(e) = text_field::run() {
            log(&format!("champ de texte : {e}"));
            std::process::exit(1);
        }
        return;
    }
    let stop_signals = block_stop_signals();
    let mut agent = match Agent::new() {
        Ok(a) => a,
        Err(e) => {
            log(&e);
            println!("{}", json!({ "ok": false, "error": e }));
            std::process::exit(1);
        }
    };
    if let Err(e) = agent.spawn_layout_thread() {
        log(&e);
    }
    // Kyber a ses écrans dès le lancement (ceux de l'ordinateur).
    let started = Instant::now();
    // Un agent tombé pendant un verrouillage laisse ses tubes.
    curtain::clear(&agent.file);
    if let Err(e) = agent.ensure_sources() {
        log(&format!("écrans de l'ordinateur : {e}"));
    }
    log(&format!(
        "prêt en {} ms ({}), fichier des écrans : {}",
        started.elapsed().as_millis(),
        agent.desk.name(),
        agent.file.display()
    ));
    // L'agent reste sur ce fil (le bureau n'est pas `Send`) : les lignes de
    // l'entrée et les signaux d'arrêt arrivent par le même canal.
    enum Event {
        Line(String),
        Stop(i32),
        /// Fin de l'entrée : Admin n'est plus là.
        End,
    }
    let (tx, rx) = std::sync::mpsc::channel::<Event>();
    use std::sync::mpsc::RecvTimeoutError;
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Stop(wait_stop_signal(&stop_signals)));
        });
    }
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(Event::Line(line)).is_err() {
                break;
            }
        }
        // Dit, pas déduit d'un canal fermé : le fil des signaux tient l'autre bout.
        let _ = tx.send(Event::End);
    });
    let mut stdout = std::io::stdout();
    loop {
        let event = match rx.recv_timeout(LOST_CHECK) {
            Ok(event) => event,
            Err(RecvTimeoutError::Timeout) => {
                agent.keep_captures();
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let line = match event {
            Event::Line(line) => line,
            Event::Stop(sig) => {
                log(&format!("signal {sig} : écrans rendus avant l'arrêt"));
                break;
            }
            Event::End => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(req) => match agent.handle(&req) {
                Ok(mut body) => {
                    if !body.is_object() {
                        body = json!({});
                    }
                    body["ok"] = json!(true);
                    body
                }
                Err(e) => json!({ "ok": false, "error": e }),
            },
            Err(_) => json!({ "ok": false, "error": "requête illisible" }),
        };
        let _ = writeln!(stdout, "{reply}");
        let _ = stdout.flush();
    }
    agent.shutdown();
    std::process::exit(0);
}

#[cfg(test)]
mod layout_tries_tests {
    use super::{LAYOUT_MAX_FAILURES, LayoutTries, SIZE_WAIT, Shared, SizeWait};
    use std::time::{Duration, Instant};

    /// Essais espacés après un échec, abandon, et nouvelle disposition qui repart de zéro.
    #[test]
    fn essais_espaces_puis_abandon() {
        let t0 = Instant::now();
        let mut tries = LayoutTries::default();
        assert!(tries.due(1, t0));
        assert!(tries.failed(1, t0, "x").is_some());
        assert!(!tries.due(1, t0 + Duration::from_millis(100)));
        assert!(tries.due(1, t0 + Duration::from_millis(600)));
        let mut logged = 1;
        for _ in 1..LAYOUT_MAX_FAILURES {
            if tries.failed(1, t0, "x").is_some() {
                logged += 1;
            }
        }
        assert!(logged < LAYOUT_MAX_FAILURES, "pas une ligne par essai");
        assert!(!tries.due(1, t0 + Duration::from_secs(3600)), "abandon");
        assert!(tries.due(2, t0), "nouvelle disposition");
    }

    /// Un bureau qui ne prend jamais la taille n'est pas interrogé sans fin.
    #[test]
    fn attente_de_la_taille_bornee() {
        let t0 = Instant::now();
        let mut wait = SizeWait::default();
        assert!(!wait.over(1, t0));
        assert!(!wait.over(1, t0 + SIZE_WAIT - Duration::from_millis(1)));
        assert!(wait.over(1, t0 + SIZE_WAIT));
        assert!(!wait.over(2, t0 + SIZE_WAIT), "une autre disposition repart de zéro");
    }

    /// Chaque disposition posée change de numéro.
    #[test]
    fn numero_change_a_chaque_disposition() {
        let mut sh = Shared::default();
        let g = sh.generation;
        sh.set_pending(None);
        assert_ne!(sh.generation, g);
    }
}

#[cfg(test)]
mod source_tests {
    #[test]
    fn un_tampon_de_plus_sous_kwin_et_en_dmabuf_seulement() {
        assert_eq!(super::dmabuf_properties(false), "");
        assert_eq!(super::dmabuf_properties(true), "dmabuf_properties = \"min-buffers=4\"\n");
    }
}

#[cfg(test)]
mod signal_tests {
    /// Un SIGHUP bloqué est rendu par `wait_stop_signal` (et ne tue pas).
    #[test]
    fn signal_d_arret_attendu() {
        let set = super::block_stop_signals();
        // Lancé par `nohup`, SIGHUP est ignoré : macOS le jetterait, et l'essai attendrait sans fin.
        // SAFETY: raise vise ce fil, où le signal est bloqué.
        unsafe {
            libc::signal(libc::SIGHUP, libc::SIG_DFL);
            libc::raise(libc::SIGHUP);
        }
        assert_eq!(super::wait_stop_signal(&set), libc::SIGHUP);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::{Area, Beside, Desk, EXTRA_SLOT, Layout, LayoutScreen, Mon, Place, Result, Shared, apply_layout, at_their_size, beside, shift_to_origin, undone};

    #[test]
    fn un_bureau_qui_defait_la_disposition_se_voit() {
        let mon = |connector: &str, virt, enabled, scale| Mon { connector: connector.into(), width: 1600, height: 1000, enabled, virt, scale, scales: vec![1.0, 2.0], ..Mon::default() };
        let screen = LayoutScreen { slot: 0, width: 1600, height: 1000, x: 0, y: 0, hidpi: true };
        let layout = Layout { screens: vec![screen], keep_others: false, beside: None, sized: true };
        let connectors = vec![Some("Meta-0".to_string())];
        assert!(!undone(&layout, &connectors, &[mon("Meta-0", true, true, 2.0), mon("HDMI-1", false, false, 1.0)]));
        assert!(undone(&layout, &connectors, &[mon("Meta-0", true, true, 1.0)]), "échelle perdue");
        assert!(undone(&layout, &connectors, &[mon("Meta-0", true, true, 2.0), mon("HDMI-1", false, true, 1.0)]), "écran rallumé");
        let lent = Layout { keep_others: true, ..layout };
        assert!(!undone(&lent, &connectors, &[mon("Meta-0", true, true, 2.0), mon("HDMI-1", false, true, 1.0)]));
    }

    #[test]
    fn la_disposition_attend_la_nouvelle_taille() {
        let mon = |connector: &str, width, height, enabled| Mon { connector: connector.into(), width, height, enabled, virt: true, ..Mon::default() };
        let screen = LayoutScreen { slot: 0, width: 1400, height: 900, x: 0, y: 0, hidpi: false };
        let layout = Layout { screens: vec![screen], keep_others: false, beside: None, sized: true };
        let connectors = vec![Some("Meta-0".to_string()), None];
        let (old, new) = (mon("Meta-0", 1920, 1080, true), mon("Meta-0", 1400, 900, true));
        assert!(!at_their_size(&layout, &connectors, &[&old]));
        assert!(at_their_size(&layout, &connectors, &[&new]));
        assert!(!at_their_size(&layout, &connectors, &[&mon("Meta-0", 1400, 900, false)]), "éteint");
        assert!(!at_their_size(&layout, &connectors, &[&mon("Meta-1", 1400, 900, true)]), "un autre écran");
    }

    #[test]
    fn un_ecran_a_gauche_fait_glisser_le_bureau() {
        // L'écran de gauche d'un Mac : (-1920, 0) ; Mutter veut tout en positif.
        assert_eq!(shift_to_origin([(0, 0), (1920, 0), (-1920, 0)].into_iter()), (1920, 0));
        assert_eq!(shift_to_origin([(0, 0), (0, -1080)].into_iter()), (0, 1080));
        assert_eq!(shift_to_origin([(0, 0), (2560, 200)].into_iter()), (0, 0));
        assert_eq!(shift_to_origin(std::iter::empty()), (0, 0));
    }
    /// Un bureau de papier : ses écrans, et la dernière disposition demandée.
    struct Paper(Vec<Mon>, bool, Mutex<Vec<(String, i32, i32, bool)>>);

    impl Desk for Paper {
        fn name(&self) -> &'static str {
            "papier"
        }
        fn monitors(&self) -> Result<Vec<Mon>> {
            Ok(self.0.clone())
        }
        fn physical_units(&self) -> Result<bool> {
            Ok(self.1)
        }
        fn apply(&self, places: &[Place]) -> Result<()> {
            *self.2.lock().unwrap() = places.iter().map(|p| (p.connector.clone(), p.x, p.y, p.primary)).collect();
            Ok(())
        }
    }

    #[test]
    fn l_ecran_en_plus_se_colle_aux_autres() {
        let main = Area { x: 0, y: 0, w: 2560, h: 1440, primary: true };
        let side = Area { x: 2560, y: 200, w: 1920, h: 1080, primary: false };
        assert_eq!(beside(&[main], 1376, 1032, false), (2560, 204));
        assert_eq!(beside(&[main], 1376, 1032, true), (-1376, 204));
        assert_eq!(beside(&[main, side], 1376, 1032, false), (4480, 224), "contre le plus à droite");
        let above = Area { y: -1440, primary: false, ..main };
        assert_eq!(beside(&[above, main], 1376, 1032, false), (2560, 204), "à côté du principal");
        assert_eq!(beside(&[], 1376, 1032, true), (0, 0));
    }

    /// Les écrans de l'ordinateur gardent leur ordre, leur échelle et leur
    /// principal ; tout glisse ensemble quand l'écran en plus est à gauche.
    #[test]
    fn les_ecrans_de_l_ordinateur_restent() {
        let mon = |connector: &str, x, y, width, height, scale, primary| Mon {
            connector: connector.into(), enabled: true, x, y, width, height, refresh: 60, scale, primary, scales: vec![1.0, 2.0], ..Mon::default()
        };
        let extra = Mon { virt: true, ..mon("Meta-0", 5000, 0, 2752, 2064, 1.0, false) };
        for (units, left, want) in [
            (false, false, [("DP-1", 0, 0, true), ("HDMI-1", 1920, 0, false), ("Meta-0", 3000, 444, false)]),
            (false, true, [("DP-1", 1376, 0, true), ("HDMI-1", 3296, 0, false), ("Meta-0", 0, 24, false)]),
        ] {
            let before = vec![mon("DP-1", 0, 0, 3840, 2160, 2.0, true), Mon { turn: 1, ..mon("HDMI-1", 1920, 0, 1920, 1080, 1.0, false) }];
            // À son arrivée, le bureau a repris la disposition d'une session : un
            // écran éteint, et plus aucun principal parmi ceux de l'ordinateur.
            let off = Mon { enabled: false, ..mon("DP-1", 0, 0, 0, 0, 1.0, false) };
            let desk = Paper(vec![off, mon("HDMI-1", 2752, 0, 1920, 1080, 1.0, false), extra.clone()], units, Mutex::default());
            let shared = Mutex::new(Shared::default());
            let screen = LayoutScreen { slot: EXTRA_SLOT, width: 2752, height: 2064, x: 0, y: 0, hidpi: true };
            let layout = Layout { screens: vec![screen], keep_others: true, beside: Some(Beside { left, before }), sized: false };
            assert_eq!(apply_layout(&desk, &shared, &layout), Ok(true));
            assert_eq!(*desk.2.lock().unwrap(), want.map(|(c, x, y, p)| (c.to_string(), x, y, p)));
            let sh = shared.lock().unwrap();
            assert_eq!(sh.places[EXTRA_SLOT], Some((want[2].1, want[2].2)));
            assert_eq!(sh.saved.as_ref().map(Vec::len), Some(2), "la disposition d'avant est gardée");
        }
    }
}
