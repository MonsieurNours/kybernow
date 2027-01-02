//! Écran virtuel adapté à l'appareil qui se connecte.
//!
//! Au début d'une session : un écran virtuel SudoVDA est créé au mode du
//! client, puis il devient le seul écran actif (les écrans physiques
//! s'éteignent). À la fin : l'écran virtuel est retiré et la disposition
//! habituelle des écrans physiques est réappliquée.
//!
//! Multi-écrans (`screens` de `prepare`, docs/multi-ecrans.md) : un écran
//! virtuel par écran de l'appareil, quatre au plus, placés comme demandé,
//! le principal en (0, 0) ; seuls ces écrans restent actifs. Le principal
//! garde l'identifiant de toujours (`KyberNow-Display`), les autres ont le
//! leur (`slot_guid`). Veille, politique de mode et filets de sécurité
//! valent pour chacun.
//!
//! Filets de sécurité :
//! - le pilote retire ses écrans s'il ne reçoit plus de signal de vie (3 s) ;
//! - l'état d'une session est écrit sur disque et nettoyé au démarrage suivant ;
//! - une session client sans nouvelles depuis 20 s, et sans flux encodé (NVIDIA, AMD ou Intel), s'arrête.
//!
//! Pendant la session, la console relit chaque seconde le mode de l'écran
//! virtuel et les écrans actifs (agent de veille, `watch.rs`) : le mode
//! courant est donné aux apps avec le signal de vie, et un écran physique
//! qui se rallume (câble rebranché, disposition réappliquée par Windows) est
//! éteint de nouveau après 2 s. Si le mode change (un jeu qui passe en
//! 1080p), la politique décide : `follow` laisse faire et l'annonce,
//! `restore` remet le mode de la session (au plus une fois toutes les 5 s).

#[cfg(windows)]
pub mod agent;
/// Les écrans d'une Station Mac ou Linux, par l'agent `kybernow-display`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod agent_backend;
/// L'agent des écrans d'une Station Mac ou Linux, par lignes JSON, avec délai.
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod agent_pipe;
#[cfg(windows)]
pub mod cursor;
pub mod extra;
pub mod hdr;
pub mod icc;
#[cfg(target_os = "macos")]
mod mac;
/// L'agent Swift de la Station Mac (écrans virtuels, et sortie son : `audio/mod.rs`).
#[cfg(target_os = "macos")]
pub fn mac_agent_path() -> Option<std::path::PathBuf> {
    mac::agent_path()
}
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
pub mod beside;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod places;
#[cfg(windows)]
pub mod pointer;
#[cfg(windows)]
mod sudovda;
#[cfg(windows)]
pub mod topology;
#[cfg(windows)]
pub mod watch;
#[cfg(windows)]
pub mod wgc;
pub mod wgc_shared;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::i18n::Msg;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// Jamais d'écran virtuel.
    Off,
    /// Seulement quand une app KyberNow annonce sa résolution.
    #[default]
    Apps,
    /// Pour toute connexion (navigateur, client Kyber…), au mode par défaut.
    All,
}

/// Que faire quand le mode de l'écran virtuel change pendant la session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModePolicy {
    /// Laisser faire (un jeu choisit sa définition) et l'annoncer.
    #[default]
    Follow,
    /// Remettre le mode demandé par l'appareil.
    Restore,
}

/// Ce qu'un appareil demande (`mode_policy` de `prepare` et du signal de
/// vie) : une politique, ou `default` pour revenir au réglage de la console
/// (profil Max ou personnalisé choisi en session).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyChoice {
    Follow,
    Restore,
    Default,
}

impl PolicyChoice {
    fn policy(self) -> Option<ModePolicy> {
        match self {
            PolicyChoice::Follow => Some(ModePolicy::Follow),
            PolicyChoice::Restore => Some(ModePolicy::Restore),
            PolicyChoice::Default => None,
        }
    }
}

/// HDR proposé aux apps (réglage « HDR » d'Admin, page Image et son).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HdrSetting {
    /// « Si l'appareil le demande » : l'écran virtuel passe en HDR pour un
    /// appareil à écran HDR (docs/hdr.md).
    #[default]
    Auto,
    /// « Jamais » : la Station ne propose pas le HDR (`reason` : `off`).
    Never,
}

/// Le bureau SDR en HDR (réglage « Bureau en HDR ») : gamma 2.2, ou la
/// courbe sRGB par morceaux de Windows (qui remonte les noirs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DesktopGamma {
    #[default]
    #[serde(rename = "2.2")]
    Gamma22,
    #[serde(rename = "srgb")]
    Srgb,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VdSettings {
    #[serde(default)]
    pub trigger: Trigger,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_refresh")]
    pub refresh: u32,
    /// Politique par défaut, quand l'app n'en donne pas (`mode_policy`).
    #[serde(default)]
    pub on_mode_change: ModePolicy,
    /// HDR : `auto` (par défaut) ou `never`.
    #[serde(default)]
    pub hdr: HdrSetting,
    /// « Bureau en HDR » : `2.2` (par défaut) ou `srgb`.
    #[serde(default)]
    pub hdr_desktop_gamma: DesktopGamma,
}

fn default_width() -> u32 {
    1920
}
fn default_height() -> u32 {
    1080
}
fn default_refresh() -> u32 {
    60
}

impl Default for VdSettings {
    fn default() -> Self {
        Self {
            trigger: Trigger::Apps,
            width: default_width(),
            height: default_height(),
            refresh: default_refresh(),
            on_mode_change: ModePolicy::default(),
            hdr: HdrSetting::default(),
            hdr_desktop_gamma: DesktopGamma::default(),
        }
    }
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
}

impl Mode {
    pub fn validate(&self) -> Result<()> {
        if !(640..=7680).contains(&self.width) || !(480..=4320).contains(&self.height) {
            bail!(Msg::new("display.resolutionRange"));
        }
        if !(24..=500).contains(&self.refresh) {
            bail!(Msg::new("display.refreshRange"));
        }
        Ok(())
    }
}

/// « Comme la fenêtre » (docs/ecran-fenetre.md) : la place à prévoir pour un
/// écran qui changera de taille pendant la session (`follow` de `prepare`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Follow {
    pub max_width: u32,
    pub max_height: u32,
    /// Pixels par point, gardés toute la session : 1 ou 2.
    #[serde(default)]
    pub scale: u32,
}

impl Follow {
    #[cfg_attr(windows, allow(dead_code))]
    fn holds(&self, width: u32, height: u32) -> bool {
        width <= self.max_width && height <= self.max_height
    }
}

#[cfg_attr(windows, allow(dead_code))]
impl Follow {
    /// Bornée comme un mode demandé, et jamais plus petite que lui.
    fn room(self, mode: Mode) -> (u32, u32) {
        (self.max_width.min(7680).max(mode.width), self.max_height.min(4320).max(mode.height))
    }

    fn hidpi(self) -> bool {
        self.scale >= 2
    }
}

/// Ce qu'une session peut demander à son écran (`resize` et `sizes` de `prepare`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ability {
    /// N'importe quelle taille, en direct.
    Live,
    /// L'écran est à refaire, sauf pour ces tailles.
    OnRequest(Vec<(u32, u32)>),
    /// Plusieurs écrans, ordinateur prêté.
    None,
}

/// Les tailles d'un écran SudoVDA créé à `built`, à sa fréquence : celles que
/// le pilote annonce à Windows à la création (`s_DefaultModes` et
/// `mode_scale_factors` de `Driver.cpp`, retrouvés dans la version livrée,
/// 1.10.9.289). Aucune commande n'en ajoute ensuite.
#[cfg_attr(not(windows), allow(dead_code))]
fn sudovda_sizes(built: Mode) -> Vec<(u32, u32)> {
    const COMMON: [(u32, u32, &[u32]); 6] = [
        (800, 600, &[30, 60, 72, 90, 120, 144, 240]),
        (1280, 720, &[30, 60, 72, 90, 120, 144]),
        (1366, 768, &[30, 60, 72, 90, 120, 144, 240]),
        (1920, 1080, &[30, 60, 72, 90, 120, 144, 240]),
        (2560, 1440, &[30, 60, 72, 90, 120, 144, 240]),
        (3840, 2160, &[30, 60, 72, 90, 120, 144, 240]),
    ];
    let scaled = [100, 50, 75, 125, 150].map(|f| (built.width * f / 100, built.height * f / 100));
    let common = COMMON.iter().filter(|(.., rates)| rates.contains(&built.refresh)).map(|&(w, h, _)| (w, h));
    let mut sizes: Vec<_> = scaled
        .into_iter()
        .chain(common)
        // Côtés pairs : ce que l'encodeur accepte.
        .filter(|&(width, height)| width % 2 == 0 && height % 2 == 0 && Mode { width, height, refresh: built.refresh }.validate().is_ok())
        .collect();
    sizes.sort_unstable();
    sizes.dedup();
    sizes
}

/// Où en est l'extinction des écrans du Mac ([`Backend::switch_off`]).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(windows, allow(dead_code))]
pub enum SwitchOff {
    /// Pas fini : à redemander dans une seconde.
    Waiting,
    Done,
    /// Abandonnée par prudence, et pourquoi.
    KeptOn(String),
}

/// Sans image sur l'appareil après ce temps, les écrans du Mac reviennent.
const PICTURE_WITHIN: Duration = Duration::from_secs(20);

/// Ce qu'est devenu l'écran ([`Manager::resize`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resize {
    Changed(Mode),
    /// Cet écran ne change pas de taille en direct : il faut le refaire.
    Rebuild,
    /// Il vient de changer ([`RESIZE_GAP`]) : rien n'a été fait.
    TooSoon,
    /// Refusé ; l'écran est à ce mode, celui d'avant.
    Failed(Mode, String),
}

/// Au plus quatre écrans par session (`screens` de `prepare`).
pub const MAX_SCREENS: usize = 4;

/// Un écran demandé par l'appareil (`screens` de `prepare`) : son mode et sa
/// place sur le bureau de Windows, en pixels, l'écran principal en (0, 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub primary: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Screen {
    /// Session à un écran : le principal, en (0, 0).
    pub fn single(mode: Mode) -> Self {
        Screen { width: mode.width, height: mode.height, refresh: mode.refresh, x: 0, y: 0, primary: true }
    }

    pub fn mode(&self) -> Mode {
        Mode { width: self.width, height: self.height, refresh: self.refresh }
    }

    /// Le même écran, à un autre mode et à une autre place.
    fn at(self, mode: Mode, x: i32, y: i32) -> Self {
        Screen { width: mode.width, height: mode.height, refresh: mode.refresh, x, y, primary: self.primary }
    }

    fn left(&self) -> i64 {
        i64::from(self.x)
    }
    fn top(&self) -> i64 {
        i64::from(self.y)
    }
    fn right(&self) -> i64 {
        self.left() + i64::from(self.width)
    }
    fn bottom(&self) -> i64 {
        self.top() + i64::from(self.height)
    }
}

/// Les intervalles [a0, a1[ et [b0, b1[ ont-ils une longueur en commun ?
fn spans_overlap(a0: i64, a1: i64, b0: i64, b1: i64) -> bool {
    a0.max(b0) < a1.min(b1)
}

fn overlapping(a: &Screen, b: &Screen) -> bool {
    spans_overlap(a.left(), a.right(), b.left(), b.right()) && spans_overlap(a.top(), a.bottom(), b.top(), b.bottom())
}

/// Deux écrans partagent-ils un segment de bord (un coin ne suffit pas :
/// Windows exige un bord commun) ?
fn touching(a: &Screen, b: &Screen) -> bool {
    ((a.right() == b.left() || b.right() == a.left()) && spans_overlap(a.top(), a.bottom(), b.top(), b.bottom()))
        || ((a.bottom() == b.top() || b.bottom() == a.top()) && spans_overlap(a.left(), a.right(), b.left(), b.right()))
}

/// Disposition demandée par un appareil : de 1 à 4 écrans, exactement un
/// principal, en (0, 0), chaque mode valide, aucun chevauchement, tous
/// reliés au principal par des bords partagés.
pub fn validate_screens(screens: &[Screen]) -> Result<()> {
    if screens.is_empty() || screens.len() > MAX_SCREENS {
        bail!(Msg::new("display.screensCount").with("max", MAX_SCREENS));
    }
    let primaries: Vec<&Screen> = screens.iter().filter(|s| s.primary).collect();
    if primaries.len() != 1 {
        bail!(Msg::new("display.screensPrimary"));
    }
    if (primaries[0].x, primaries[0].y) != (0, 0) {
        bail!(Msg::new("display.screensOrigin"));
    }
    for s in screens {
        s.mode().validate()?;
    }
    for (i, a) in screens.iter().enumerate() {
        if screens[i + 1..].iter().any(|b| overlapping(a, b)) {
            bail!(Msg::new("display.screensOverlap"));
        }
    }
    let start = screens.iter().position(|s| s.primary).unwrap_or(0);
    let mut reached = vec![false; screens.len()];
    reached[start] = true;
    let mut todo = vec![start];
    while let Some(i) = todo.pop() {
        for j in 0..screens.len() {
            if !reached[j] && touching(&screens[i], &screens[j]) {
                reached[j] = true;
                todo.push(j);
            }
        }
    }
    if reached.contains(&false) {
        bail!(Msg::new("display.screensApart"));
    }
    Ok(())
}

/// Ordre de création : le principal d'abord, puis les autres dans l'ordre de
/// la demande. Le rang dans cet ordre donne l'identifiant de l'écran.
fn slot_order(screens: &[Screen]) -> Vec<usize> {
    let primary = screens.iter().position(|s| s.primary).unwrap_or(0);
    std::iter::once(primary).chain((0..screens.len()).filter(|i| *i != primary)).collect()
}

/// « KyberNow écran virtuel », identifiant stable du moniteur SudoVDA de
/// l'écran principal (celui de toujours, pour une session à un écran).
const VIRTUAL_DISPLAY_GUID: [u8; 16] = *b"KyberNow-Display";

/// Identifiant stable du moniteur de rang `slot` (0 : le principal) :
/// `KyberNow-Display`, puis `02-KyberNow-Disp` à `04-…`. Windows retrouve
/// ainsi les réglages de chaque écran (échelle) d'une session à l'autre.
/// SudoVDA fait des 4 premiers octets le numéro de série de l'EDID : ils
/// diffèrent d'un écran à l'autre, pour que Windows ne les confonde pas.
pub fn slot_guid(slot: usize) -> [u8; 16] {
    if slot == 0 {
        return VIRTUAL_DISPLAY_GUID;
    }
    let mut guid = *b"00-KyberNow-Disp";
    let n = (slot + 1) as u8;
    guid[0] = b'0' + n / 10;
    guid[1] = b'0' + n % 10;
    guid
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    App,
    Auto,
    Test,
}

/// Où retrouver l'écran créé dans la configuration d'affichage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Created {
    pub luid_low: u32,
    pub luid_high: i32,
    pub target: u32,
}

/// Nombres séparés par des virgules (arguments de l'agent d'affichage).
fn numbers<const N: usize>(arg: &str) -> Result<[i64; N]> {
    let parts: Vec<i64> = arg.split(',').map(|p| p.trim().parse::<i64>()).collect::<std::result::Result<_, _>>()
        .map_err(|_| anyhow::anyhow!("argument d'écran illisible : {arg}"))?;
    <[i64; N]>::try_from(parts).map_err(|_| anyhow::anyhow!("argument d'écran : {N} nombres attendus dans {arg}"))
}

fn narrow<T: TryFrom<i64>>(n: i64, arg: &str) -> Result<T> {
    T::try_from(n).map_err(|_| anyhow::anyhow!("argument d'écran hors limites : {arg}"))
}

impl Created {
    /// `luid_low,luid_high,target` (veille des écrans d'une session).
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn to_arg(&self) -> String {
        format!("{},{},{}", self.luid_low, self.luid_high, self.target)
    }

    pub fn parse(arg: &str) -> Result<Self> {
        let [low, high, target] = numbers::<3>(arg)?;
        Ok(Created { luid_low: narrow(low, arg)?, luid_high: narrow(high, arg)?, target: narrow(target, arg)? })
    }
}

/// Un écran virtuel à placer, tel que l'agent d'affichage le reçoit
/// (`display-agent isolate-many --screen …`, le principal en premier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Placement {
    pub created: Created,
    pub mode: Mode,
    pub x: i32,
    pub y: i32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Placement {
    /// `luid_low,luid_high,target,width,height,refresh,x,y`
    pub fn to_arg(&self) -> String {
        format!("{},{},{},{},{},{}", self.created.to_arg(), self.mode.width, self.mode.height, self.mode.refresh, self.x, self.y)
    }

    /// Place d'un écran que Windows a mis à `width` × `height` au lieu du mode
    /// demandé : collé du même côté que demandé (un écran à gauche du
    /// principal garde son bord droit, un écran au-dessus son bord bas).
    pub fn anchored(&self, width: u32, height: u32) -> (i32, i32) {
        let right = i64::from(self.x) + i64::from(self.mode.width);
        let bottom = i64::from(self.y) + i64::from(self.mode.height);
        let x = if right <= 0 { right - i64::from(width) } else { i64::from(self.x) };
        let y = if bottom <= 0 { bottom - i64::from(height) } else { i64::from(self.y) };
        (x as i32, y as i32)
    }

    pub fn parse(arg: &str) -> Result<Self> {
        let [low, high, target, width, height, refresh, x, y] = numbers::<8>(arg)?;
        Ok(Placement {
            created: Created { luid_low: narrow(low, arg)?, luid_high: narrow(high, arg)?, target: narrow(target, arg)? },
            mode: Mode { width: narrow(width, arg)?, height: narrow(height, arg)?, refresh: narrow(refresh, arg)? },
            x: narrow(x, arg)?,
            y: narrow(y, arg)?,
        })
    }
}

/// Ce que Windows affiche pendant la session (agent de veille).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observed {
    /// Mode courant de l'écran virtuel principal (0 × 0 s'il n'est plus actif).
    pub mode: Mode,
    #[serde(skip)]
    pub gdi_name: String,
    /// Écrans actifs, écrans virtuels compris.
    pub displays: u32,
    /// Écrans actifs autres que les écrans virtuels (écrans physiques rallumés).
    pub others: u32,
    /// Mode courant et nom GDI des autres écrans virtuels, dans l'ordre de
    /// la session (vide pour une session à un écran).
    #[serde(skip)]
    pub extra: Vec<(Mode, String)>,
}

impl Observed {
    /// Mode et nom GDI de l'écran de rang `i` de la session (0 : le principal).
    fn slot(&self, i: usize) -> Option<(Mode, &str)> {
        if i == 0 {
            Some((self.mode, self.gdi_name.as_str()))
        } else {
            self.extra.get(i - 1).map(|(m, g)| (*m, g.as_str()))
        }
    }
}

/// Un écran actif de l'ordinateur (partage depuis le PC, KyberNow Share).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalDisplay {
    /// Nom GDI (`\\.\DISPLAY1`).
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub refresh: u32,
    /// Placé en (0, 0) : l'écran principal de Windows.
    pub primary: bool,
}

/// Identifiant d'un écran pour Kyber, le même que txproto : le CRC-32 du nom
/// GDI (`AV_CRC_32_IEEE` de FFmpeg, valeur de départ tous les bits à 1, sans
/// inversion finale), comme `display_id` du correctif 0008.
///
/// Station Mac (`mac:<numéro>`, `display/mac.rs`) : la capture
/// ScreenCaptureKit numérote ses écrans par `sp_iosys_gen_identifier` : le
/// même CRC sur trois entiers de 32 bits (petit-boutistes) : le type du
/// contexte (`SP_TYPE_CONTEXT`, 2), le numéro d'écran de macOS
/// (`CGDirectDisplayID`) et le type d'entrée (`SP_IO_TYPE_VIDEO_DISPLAY`, 1).
/// Station Linux (`linux:<numéro>`, `display/linux.rs`) : le numéro est
/// l'identifiant que l'agent écrit dans le fichier des écrans de Kyber.
pub fn kyber_display_id(name: &str) -> u32 {
    if let Some(id) = name.strip_prefix("linux:").and_then(|n| n.parse::<u32>().ok()) {
        return id;
    }
    if let Some(id) = name.strip_prefix("mac:").and_then(|n| n.parse::<u32>().ok()) {
        let bytes: Vec<u8> = [2u32, id, 1u32].iter().flat_map(|v| v.to_le_bytes()).collect();
        return kyber_crc(&bytes);
    }
    kyber_crc(name.as_bytes())
}

fn kyber_crc(bytes: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, entry) in t.iter_mut().enumerate() {
            let mut c = (i as u32) << 24;
            for _ in 0..8 {
                c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
            }
            *entry = c.swap_bytes();
        }
        t
    });
    bytes.iter().fold(u32::MAX, |crc, &b| table[((crc ^ u32::from(b)) & 0xff) as usize] ^ (crc >> 8))
}

/// Les écrans dans l'ordre où le partage les propose : le principal d'abord,
/// puis de gauche à droite et de haut en bas (« Écran 1 », « Écran 2 »…).
pub fn order_displays(mut list: Vec<PhysicalDisplay>) -> Vec<PhysicalDisplay> {
    list.sort_by_key(|d| (!d.primary, d.x, d.y));
    list
}

/// Ce qu'une session a mis en place (réponse de `prepare`).
#[derive(Debug, Clone)]
pub struct Started {
    /// Résultat de l'isolement pour l'écran principal (`applied`).
    pub applied: Value,
    /// Écrans en place, dans l'ordre de la demande ; `None` : pas créé.
    pub screens: Vec<Option<Screen>>,
    /// HDR obtenu pour chaque écran, dans l'ordre de la demande (`hdr` de
    /// la réponse de `prepare`) ; `false` pour un écran pas créé.
    pub hdr: Vec<bool>,
}

/// HDR de l'écran du PC gardé ce temps (`Manager::display_hdr_cached`).
const DISPLAY_HDR_CACHE: Duration = Duration::from_secs(30);
/// Un écran physique rallumé n'est éteint qu'après ce délai de stabilité.
const PHYSICAL_DEBOUNCE: Duration = Duration::from_secs(2);
/// Au plus un nouvel isolement dans cet intervalle (Windows qui insiste).
const REISOLATE_COOLDOWN: Duration = Duration::from_secs(10);
/// L'écran vient de suivre la fenêtre : le bureau se remet en place (GNOME
/// change la taille avec l'image, un instant après la demande), la veille attend.
const RESIZE_GRACE: Duration = Duration::from_secs(4);
/// Entre deux changements de taille. Les apps attendent 800 ms : une demande
/// plus rapprochée vient d'une app en défaut, et l'écran ne clignote pas.
const RESIZE_GAP: Duration = Duration::from_millis(500);

/// L'agent du Mac dit que macOS ne répond pas (`agent_pipe.rs`).
fn is_frozen(e: &anyhow::Error) -> bool {
    e.chain().any(|cause| cause.downcast_ref::<Msg>().is_some_and(|m| m.key == "api.displaysStuck"))
}
/// Politique `restore` : au plus une remise du mode dans cet intervalle.
const MODE_FIX_INTERVAL: Duration = Duration::from_secs(5);
/// Un jeu qui remet sa définition après chaque remise : au bout de trois
/// remises en une minute, la console laisse faire pour le reste de la session.
const MAX_MODE_FIXES: usize = 3;
const MODE_FIX_WINDOW: Duration = Duration::from_secs(60);
/// Windows qui rallume sans cesse un écran : au bout de cinq isolements en
/// deux minutes, ou de trois échecs de suite, la console renonce.
const MAX_REISOLATIONS: usize = 5;
const REISOLATE_WINDOW: Duration = Duration::from_secs(120);
const MAX_REISOLATE_FAILURES: u32 = 3;

/// Même mode, à 1 Hz près (Windows dit 59 pour 59,94).
fn same_mode(a: Mode, b: Mode) -> bool {
    a.width == b.width && a.height == b.height && a.refresh.abs_diff(b.refresh) <= 1
}

/// Mode réellement obtenu à la création (`applied`), sinon celui demandé.
fn applied_mode(applied: &Value, requested: Mode) -> Mode {
    let n = |k: &str| applied[k].as_u64().filter(|v| *v > 0).map(|v| v as u32);
    match (n("width"), n("height")) {
        (Some(width), Some(height)) => Mode { width, height, refresh: n("refresh").unwrap_or(requested.refresh) },
        _ => requested,
    }
}

/// Mode et place obtenus pour chaque écran donné à l'isolement (même ordre) ;
/// `None` : Windows ne l'a pas activé. Une session à un écran n'a pas de
/// liste `screens` : son écran est en (0, 0).
fn placed_screens(applied: &Value, asked: &[Screen]) -> Vec<Option<Screen>> {
    let list = applied["screens"].as_array();
    asked
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let entry = match list {
                Some(list) => list.get(i).filter(|v| !v.is_null()),
                None => (i == 0).then_some(applied),
            };
            match entry {
                Some(v) => {
                    let pos = |k: &str| v[k].as_i64().map(|n| n as i32);
                    Some(s.at(applied_mode(v, s.mode()), pos("x").unwrap_or(s.x), pos("y").unwrap_or(s.y)))
                }
                // Le principal est toujours là quand l'isolement réussit.
                None if i == 0 => Some(*s),
                None => None,
            }
        })
        .collect()
}

/// Ce que l'agent d'affichage a noté en plaçant les écrans (mode refusé,
/// proposé ou non par Windows…) : il n'a pas de journal, Admin l'écrit dans
/// le sien et le retire du résultat.
fn log_notes(applied: &mut Value) {
    let Some(o) = applied.as_object_mut() else { return };
    // Ce que Windows a mis en place pour chaque écran (mode, place, échelle).
    if let Some(facts) = o.remove("facts") {
        for fact in facts.as_array().into_iter().flatten().filter_map(Value::as_str) {
            tracing::info!("écrans virtuels : {fact}");
        }
    }
    if let Some(notes) = o.remove("notes") {
        for note in notes.as_array().into_iter().flatten().filter_map(Value::as_str) {
            tracing::warn!("écrans virtuels : {note}");
        }
    }
}

/// « 1920 × 1080 à 60 Hz » (journaux).
fn label(m: Mode) -> String {
    format!("{} × {} à {} Hz", m.width, m.height, m.refresh)
}

/// Le même, en paramètre d'un événement : écrit dans la langue de qui lit.
fn mode_param(m: Mode) -> Value {
    Msg::new("fmt.mode").with("width", m.width).with("height", m.height).with("refresh", m.refresh).to_value()
}

/// Autres serveurs de streaming, d'après le nom de leur exécutable : ils
/// pilotent eux aussi les écrans (disposition, écrans virtuels ; Apollo parle
/// au même pilote SudoVDA que la Station).
fn other_streamer(exe: &str) -> Option<&'static str> {
    match exe.to_ascii_lowercase().as_str() {
        // Apollo garde le nom d'exécutable de Sunshine.
        "sunshine.exe" | "sunshinesvc.exe" => Some("Sunshine ou Apollo"),
        "parsecd.exe" => Some("Parsec"),
        _ => None,
    }
}

/// Cran de la taille du pointeur de Windows (1 à 15, base de 32 px plus 16
/// par cran, comme la page Accessibilité › Pointeur de la souris) qui dépasse
/// 64 pixels réels à l'échelle `min_scale` (en %) : au-delà de 64 × 64,
/// SudoVDA ne peut plus en faire un curseur matériel. Rend (cran, base).
pub fn pointer_step(min_scale: u32) -> (u32, u32) {
    let scale = min_scale.max(100);
    (1..=15).map(|n| (n, 32 + (n - 1) * 16)).find(|(_, base)| base * scale / 100 > 64).unwrap_or((15, 256))
}

/// « 72 px réels à 150 %, soit 48 px logiques » (journal), d'après la mesure de l'agent.
fn shown_label(v: &Value) -> String {
    match (v["px"].as_u64(), v["scale"].as_u64(), v["logical"].as_u64()) {
        (Some(px), Some(scale), Some(logical)) => format!("{px} px réels à {scale} %, soit {logical} px logiques"),
        _ => "illisible".to_string(),
    }
}

/// Taille du pointeur d'avant la session (valeurs du profil ; `None` : absente).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct PointerRecord {
    previous_base: Option<u32>,
    previous_size: Option<u32>,
}

/// Fichier `pointer-size-session.json` : la taille à rendre, par compte
/// Windows (SID). Clé vide : fiche d'avant la 0.6.0, sans compte, rendue
/// au compte connecté.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PointerRecords {
    users: std::collections::BTreeMap<String, PointerRecord>,
}

impl PointerRecords {
    fn parse(text: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(text).ok()?;
        if v.get("users").is_some() {
            return serde_json::from_value(v).ok();
        }
        let legacy: PointerRecord = serde_json::from_value(v).ok()?;
        Some(Self { users: [(String::new(), legacy)].into() })
    }
}

/// Une remise du mode d'un écran (politique `restore`).
struct Fix {
    /// Rang de l'écran dans la session.
    slot: usize,
    gdi_name: String,
    /// Mode vu sur l'ordinateur, et celui à remettre.
    from: Mode,
    target: Mode,
}

/// Un écran virtuel de la session.
struct Slot {
    guid: [u8; 16],
    created: Created,
    /// Mode demandé au pilote à la création : ses autres modes en viennent.
    built: Mode,
    /// Rang de l'écran dans la demande de l'appareil.
    index: usize,
    /// Mode et place obtenus à la création : la référence pour dire que le
    /// mode a changé.
    placed: Screen,
    /// Nom GDI (`\\.\DISPLAY6`), s'il est connu (capture WGC des secondaires).
    gdi_name: Option<String>,
    /// Dernier mode inattendu annoncé dans le fil (une fois par mode).
    announced: Option<Mode>,
    /// HDR en place (confirmé par Windows).
    hdr: bool,
    /// HDR de l'écran avant que la session y touche (à remettre à la fin) ;
    /// `None` : jamais touché.
    hdr_original: Option<bool>,
    /// Valeurs de l'écran de l'appareil posées (profil et blanc), en HDR.
    luminance: Option<hdr::ScreenLuminance>,
    /// Notre profil posé, et le profil et le blanc d'avant, à remettre.
    color: Option<hdr::ColorOriginal>,
    /// Vérification du HDR au début de la session (ce que voient les jeux).
    check: Option<hdr::HdrCheck>,
}

impl Slot {
    fn target(&self) -> Mode {
        self.placed.mode()
    }
}

struct Session {
    origin: Origin,
    /// Écrans demandés, dans l'ordre de la demande (un seul : session à un écran).
    layout: Vec<Screen>,
    /// Écrans créés, le principal en premier.
    slots: Vec<Slot>,
    user: Option<String>,
    /// Appareil pour lequel l'écran a été créé (apps à partir de 0.2.5).
    device: Option<String>,
    started_at: u64,
    last_seen: Instant,
    until: Option<Instant>,
    applied: Value,
    /// Dernier état lu par la veille.
    observed: Option<Observed>,
    /// Écrans physiques vus allumés depuis cet instant.
    others_since: Option<Instant>,
    /// Dernier changement de taille demandé par la fenêtre de l'app.
    resized_at: Option<Instant>,
    /// Écrans du Mac encore à éteindre.
    to_switch_off: bool,
    /// L'appareil dit s'il a montré une image ; `None` : il ne le dit pas
    /// (apps d'avant 0.90), rien à en conclure.
    picture: Option<bool>,
    /// Depuis quand elle est attendue ; `None` : plus rien à vérifier.
    picture_from: Option<Instant>,
    last_reisolate: Option<Instant>,
    /// Politique donnée par l'app (sinon, celle des réglages).
    policy: Option<ModePolicy>,
    last_mode_fix: Option<Instant>,
    /// Remises du mode de la dernière minute ; au-delà, la console renonce.
    mode_fixes: Vec<Instant>,
    restore_gave_up: bool,
    /// Isolements refaits des deux dernières minutes, échecs de suite.
    reisolations: Vec<Instant>,
    reisolate_failures: u32,
    reisolate_gave_up: bool,
    /// Prêt de l'ordinateur : les écrans physiques restent allumés (couverts
    /// par le cache de l'agent de console), jamais réisolés.
    keep_others: bool,
}

impl Session {
    /// Politique en vigueur : celle de l'app, sinon le réglage ; `follow` si
    /// la console a renoncé à remettre le mode.
    fn effective_policy(&self, default: ModePolicy) -> ModePolicy {
        if self.restore_gave_up { ModePolicy::Follow } else { self.policy.unwrap_or(default) }
    }

    /// Mode demandé pour l'écran principal.
    fn mode(&self) -> Mode {
        self.layout[self.slots[0].index].mode()
    }

    /// Ce qui est en place, pour la réponse de `prepare`.
    fn started(&self) -> Started {
        let mut screens = vec![None; self.layout.len()];
        let mut hdr = vec![false; self.layout.len()];
        for slot in &self.slots {
            screens[slot.index] = Some(slot.placed);
            hdr[slot.index] = slot.hdr;
        }
        Started { applied: self.applied.clone(), screens, hdr }
    }

    /// Vérification du HDR de chaque écran, dans l'ordre de la demande.
    fn hdr_checks(&self) -> Vec<Option<hdr::HdrCheck>> {
        let mut checks = vec![None; self.layout.len()];
        for slot in &self.slots {
            checks[slot.index] = slot.check.clone();
        }
        checks
    }
}

/// Fil des événements de la console (vue d'ensemble).
pub type EventSink = Arc<dyn Fn(&str, Msg) + Send + Sync>;

/// Fichier écrit pendant une session, pour nettoyer après un plantage.
#[derive(Serialize, Deserialize)]
struct Record {
    /// Écran principal (seul champ des versions à un écran).
    guid: String,
    /// Tous les écrans créés, le principal compris.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    guids: Vec<String>,
}

impl Record {
    fn guids(&self) -> Vec<[u8; 16]> {
        std::iter::once(&self.guid)
            .chain(self.guids.iter())
            .filter_map(|g| hex::decode(g).ok())
            .filter_map(|b| <[u8; 16]>::try_from(b.as_slice()).ok())
            .fold(Vec::new(), |mut all, g| {
                if !all.contains(&g) {
                    all.push(g);
                }
                all
            })
    }
}

/// État d'origine du HDR d'un écran virtuel touché par une session
/// (`hdr-session.json`) : remis à la fin, au redémarrage après un plantage,
/// ou à la prochaine création de l'écran si celui-ci a disparu entre-temps
/// (Windows garde le HDR de l'écran d'une fois sur l'autre).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct HdrRecord {
    guid: String,
    original: bool,
    /// Où le retrouver, s'il existe encore.
    #[serde(flatten)]
    created: Created,
    /// Profil de couleur et blanc d'avant, et notre profil à retirer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    color: Option<hdr::ColorOriginal>,
    /// Dernière vérification du HDR de l'écran (ce que voient les jeux).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check: Option<hdr::HdrCheck>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct HdrRecords {
    #[serde(default)]
    screens: Vec<HdrRecord>,
}

/// Un écran dont le HDR est à changer.
struct HdrTarget {
    /// Rang dans les écrans de la session (0 : le principal).
    slot: usize,
    guid: [u8; 16],
    created: Created,
    name: Option<String>,
    original: Option<bool>,
    want: bool,
    /// Valeurs de l'écran de l'appareil à poser (HDR voulu).
    luminance: Option<hdr::ScreenLuminance>,
    /// Couleur posée par une session, connue d'avance.
    color: Option<hdr::ColorOriginal>,
}

/// Ce qu'une bascule a donné pour un écran.
struct HdrDone {
    slot: usize,
    active: bool,
    original: bool,
    luminance: Option<hdr::ScreenLuminance>,
    color: Option<hdr::ColorOriginal>,
    check: Option<hdr::HdrCheck>,
    /// HDR coupé puis remis (voie `Toggle`) : une capture WGC est à relancer.
    toggled: bool,
}

/// Ce qu'ont donné les voies de la vérification, par rang de la demande.
struct Ladder {
    way: Vec<Option<hdr::Way>>,
    tries: Vec<Vec<hdr::Try>>,
    user: Vec<Option<hdr::UserSeen>>,
    toggled: Vec<bool>,
}

impl Ladder {
    fn new(n: usize) -> Self {
        Ladder { way: vec![None; n], tries: vec![Vec::new(); n], user: vec![None; n], toggled: vec![false; n] }
    }
}

/// Attente de chaque voie de la vérification du HDR (Windows applique le profil en différé).
const CHECK_WAIT_MS: u64 = 2_000;

/// HDR voulu pour chaque écran d'une demande : les valeurs de l'écran de
/// l'appareil pour un écran en HDR, `None` pour un écran en SDR.
pub type HdrWish = Option<hdr::ScreenLuminance>;

/// Les écrans de `slots` à passer au HDR de `hdr` (rang de la demande) ;
/// avec `changes_only`, seulement ceux dont le HDR ou les valeurs changent.
fn hdr_targets(slots: &[Slot], hdr: &[HdrWish], changes_only: bool) -> Vec<HdrTarget> {
    slots
        .iter()
        .enumerate()
        .map(|(i, s)| (i, s, hdr.get(s.index).copied().flatten().map(hdr::ScreenLuminance::bounded)))
        .filter(|(_, s, wish)| !changes_only || wish.is_some() != s.hdr || (wish.is_some() && *wish != s.luminance))
        .map(|(i, s, wish)| HdrTarget {
            slot: i,
            guid: s.guid,
            created: s.created,
            name: s.gdi_name.clone(),
            original: s.hdr_original,
            want: wish.is_some(),
            luminance: wish,
            color: s.color.clone(),
        })
        .collect()
}

/// Écrans secondaires capturés par WGC (nom GDI, fréquence).
fn wgc_screens(slots: &[Slot]) -> Vec<(String, u32)> {
    slots.iter().skip(1).filter_map(|s| s.gdi_name.clone().map(|g| (g, s.placed.refresh))).collect()
}

trait Backend: Send + Sync {
    fn driver(&self) -> Result<Value>;
    /// Ce système peut créer des écrans virtuels (faux : Station Mac sans agent).
    fn supported(&self) -> bool {
        true
    }
    /// Pilote simulé (développement hors Windows et hors Station Mac).
    fn simulated(&self) -> bool {
        false
    }
    /// Contournements propres à SudoVDA sous Windows, pour plusieurs écrans :
    /// pointeur agrandi et capture WGC des écrans secondaires (faux sur Mac).
    fn windows_workarounds(&self) -> bool {
        true
    }
    /// Exécutables en marche sur l'ordinateur (pour repérer un autre serveur de streaming).
    fn process_names(&self) -> Vec<String>;
    /// SID du compte connecté à la session console (`None` : personne).
    fn console_user(&self) -> Option<String>;
    /// Taille du pointeur en ce moment (profil de l'utilisateur de la
    /// console), avec le SID de son compte ; voir `cursor::read`.
    fn read_pointer(&self) -> Result<(String, PointerRecord)>;
    /// Agrandit le pointeur de Windows au cran `step` s'il est plus petit
    /// (profil de l'utilisateur de la session) ; voir `cursor::enlarge`.
    fn enlarge_pointer(&self, step: u32, base: u32) -> Result<Value>;
    /// Remet la taille du pointeur d'avant la session, pour le compte `sid`
    /// seulement (l'agent refuse s'il tourne avec un autre compte).
    fn restore_pointer(&self, sid: &str, record: PointerRecord) -> Result<Value>;
    /// Capture WGC des écrans secondaires (nom GDI, fréquence) : un agent par
    /// écran, avec le compte de l'utilisateur, attendu jusqu'à ce qu'il soit
    /// prêt (`wgc.rs`). Rend, pour chaque écran, ce qu'il a annoncé ou l'échec.
    fn start_wgc(&self, screens: &[(String, u32)]) -> Vec<(String, Result<Value>)>;
    /// Arrête les captures WGC (elles s'arrêtent d'elles-mêmes en 15 s sans Admin).
    fn stop_wgc(&self);
    /// Crée l'écran de rang `slot` (0 : le principal ; donne son numéro de série).
    fn create(&self, guid: [u8; 16], slot: usize, mode: Mode) -> Result<Created>;
    fn remove(&self, guid: [u8; 16]) -> Result<()>;
    fn ping(&self) -> Result<()>;
    /// Ne garde actifs que ces écrans virtuels (le principal en premier), à
    /// leur mode et à leur place. Avec plusieurs écrans, le résultat donne
    /// dans `screens` ce qui est en place pour chacun (null : pas activé).
    fn isolate(&self, screens: &[(Created, Screen)]) -> Result<Value>;
    /// Prêt de l'ordinateur : comme `isolate`, en gardant les écrans physiques allumés.
    fn isolate_keeping_others(&self, screens: &[(Created, Screen)]) -> Result<Value> {
        self.isolate(screens)
    }
    fn restore(&self) -> Result<()>;
    /// Début et fin de la veille des écrans créés (le principal en premier).
    fn watch(&self, created: &[Created]);
    fn unwatch(&self);
    /// Dernier état vu par la veille (None : inconnu pour l'instant).
    fn observe(&self) -> Option<Observed>;
    /// Remet `mode` sur l'écran `gdi_name` ; rend le mode obtenu.
    fn set_mode(&self, gdi_name: &str, mode: Mode) -> Result<Mode>;
    /// Avant `create` : l'écran suivra la fenêtre de l'app, ou non.
    fn reserve(&self, _: Option<Follow>) {}
    /// Éteint un écran physique de plus, sans attendre (Station Mac : `isolate`
    /// dit combien il en reste, `to_switch_off`).
    fn switch_off(&self) -> Result<SwitchOff> {
        Ok(SwitchOff::Done)
    }
    /// Rallume les écrans physiques jusqu'à la fin de la session ; faux : ce
    /// système ne sait pas, ou n'en a pas besoin.
    fn light(&self) -> Result<bool> {
        Ok(false)
    }
    /// L'écran en place peut prendre n'importe quelle taille par `set_mode`.
    /// Faux sous Windows : SudoVDA fixe ses modes à la création de l'écran.
    fn resizes(&self) -> bool {
        false
    }
    /// L'écran en place peut-il prendre cette taille ? Faux au-delà de la place
    /// réservée à sa création (Mac) : un écran plus grand a été branché depuis.
    fn has_room(&self, _width: u32, _height: u32) -> bool {
        true
    }
    /// Les tailles qu'un écran créé à `built` prend par `set_mode`, à la même
    /// fréquence, quand il ne les prend pas toutes.
    fn known_sizes(&self, _built: Mode) -> Vec<(u32, u32)> {
        Vec::new()
    }
    /// L'écran en plus (docs/ecran-en-plus.md) : ce que ce système permet.
    fn extends(&self) -> extra::Extends {
        extra::Extends::No
    }
    /// Un écran de plus à côté des autres, qui ne changent pas.
    fn extend(&self, _: &extra::Ask) -> Result<extra::Extra> {
        bail!("pas d'écran en plus sur ce système")
    }
    fn retract(&self) -> Result<()> {
        Ok(())
    }
    /// Les écrans actifs de l'ordinateur (partage depuis le PC).
    fn displays(&self) -> Result<Vec<PhysicalDisplay>>;
    /// Passe chaque écran virtuel au HDR voulu et attend que Windows le
    /// confirme (2 s au plus) ; rend, pour chacun, ce qui est en place
    /// (`hdr.rs`). Un écran sans HDR possible ou refusé le dit dans `error`.
    fn set_hdr(&self, asks: &[hdr::HdrAsk]) -> Result<Vec<hdr::HdrSeen>>;
    /// HDR de l'écran principal du PC, lu sans rien changer (session sans écran virtuel).
    fn display_hdr(&self) -> Result<hdr::HdrSeen>;
    /// Notre profil associé (ou retiré) dans la portée du compte de
    /// l'utilisateur, par l'agent lancé avec son compte dans sa session ;
    /// relit ensuite `GetDesc1` (`wait_ms` au plus).
    fn hdr_user(&self, request: &hdr::UserRequest) -> Result<Vec<hdr::UserSeen>>;
}

pub struct Manager {
    backend: Box<dyn Backend>,
    data_dir: PathBuf,
    session: Mutex<Option<Session>>,
    /// L'écran en plus (`extra.rs`), à part de la session.
    extra: Mutex<Option<extra::Extra>>,
    /// Sérialise les opérations longues (création, isolement, restauration).
    ops: Mutex<()>,
    /// Début, puis fin du dernier changement de taille.
    last_resize: Mutex<Option<Instant>>,
    last_error: Mutex<Option<String>>,
    /// Un écran virtuel existe : le fil des signaux de vie doit pinguer le pilote.
    alive: AtomicBool,
    /// La prochaine session garde les écrans physiques allumés (prêt).
    keep_others: AtomicBool,
    /// La prochaine session suivra la fenêtre de l'app.
    follow: Mutex<Option<Follow>>,
    /// Sérialise l'agrandissement et la remise du pointeur.
    pointer: Mutex<()>,
    /// Pointeur agrandi pour la session en cours : pas de remise au repos.
    pointer_in_use: AtomicBool,
    /// Remise au repos manquée : pas de nouvel essai avant cet instant.
    pointer_retry_after: Mutex<Option<Instant>>,
    pub settings: Mutex<VdSettings>,
    events: Mutex<Option<EventSink>>,
    /// Un partage lancé depuis le PC est ouvert (KyberNow Share) : pas
    /// d'écran virtuel automatique (« Pour toute connexion »), les écrans de
    /// l'utilisateur restent allumés.
    sharing: AtomicBool,
    /// HDR de l'écran principal du PC, lu il y a moins de 30 s (`info`).
    display_hdr_seen: Mutex<Option<(Instant, bool)>>,
    /// La voie qui a fait suivre `GetDesc1` au profil (`hdr::Way`), gardée
    /// tant qu'Admin tourne : les voies d'avant sont ensuite faites sans attendre.
    hdr_way: Mutex<Option<hdr::Way>>,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Manager {
    /// Des écrans virtuels peuvent être créés ici (faux sur une Station Mac,
    /// docs/station-macos.md) : sinon, `prepare` prend l'écran tel qu'il est.
    pub fn supported(&self) -> bool {
        self.backend.supported()
    }

    pub fn new(data_dir: PathBuf, settings: VdSettings) -> Arc<Self> {
        #[cfg(windows)]
        let backend: Box<dyn Backend> = Box::new(windows::WinBackend::new(data_dir.clone()));
        // Station Mac : écrans `CGVirtualDisplay` par l'agent kybernow-display
        // (docs/station-macos.md, jalon 3) ; sans lui, l'écran du Mac tel quel.
        #[cfg(target_os = "macos")]
        let backend: Box<dyn Backend> = match (crate::mac::is_station(), mac::agent_path()) {
            (true, Some(path)) => Box::new(mac::backend(path)),
            (true, None) => {
                tracing::warn!("agent des écrans virtuels introuvable (kybernow-display) : l'écran du Mac tel qu'il est");
                Box::new(Absent)
            }
            (false, _) => Box::new(Simulated::default()),
        };
        // Station Linux : écrans virtuels de GNOME par l'agent kybernow-display
        // (docs/station-linux.md) ; sans lui, les écrans tels quels.
        #[cfg(target_os = "linux")]
        let backend: Box<dyn Backend> = match (crate::linux::is_station(), linux::agent_path()) {
            (true, Some(path)) => Box::new(linux::backend(path)),
            (true, None) => {
                tracing::warn!("agent des écrans introuvable (kybernow-display) : les écrans tels qu'ils sont");
                Box::new(Absent)
            }
            (false, _) => Box::new(Simulated::default()),
        };
        #[cfg(all(not(windows), not(target_os = "macos"), not(target_os = "linux")))]
        let backend: Box<dyn Backend> = Box::new(Simulated::default());
        Self::with_backend(data_dir, settings, backend)
    }

    fn with_backend(data_dir: PathBuf, settings: VdSettings, backend: Box<dyn Backend>) -> Arc<Self> {
        Arc::new(Self {
            backend,
            data_dir,
            session: Mutex::new(None),
            extra: Mutex::new(None),
            ops: Mutex::new(()),
            last_resize: Mutex::new(None),
            last_error: Mutex::new(None),
            alive: AtomicBool::new(false),
            keep_others: AtomicBool::new(false),
            follow: Mutex::new(None),
            pointer: Mutex::new(()),
            pointer_in_use: AtomicBool::new(false),
            pointer_retry_after: Mutex::new(None),
            settings: Mutex::new(settings),
            events: Mutex::new(None),
            sharing: AtomicBool::new(false),
            display_hdr_seen: Mutex::new(None),
            hdr_way: Mutex::new(None),
        })
    }

    /// Partage depuis le PC ouvert ou fermé (voir `sharing`).
    pub fn set_sharing(&self, on: bool) {
        self.sharing.store(on, Ordering::SeqCst);
    }

    pub fn sharing(&self) -> bool {
        self.sharing.load(Ordering::SeqCst)
    }

    /// Les écrans actifs de l'ordinateur, dans l'ordre du partage.
    pub fn displays(&self) -> Result<Vec<PhysicalDisplay>> {
        Ok(order_displays(self.backend.displays()?))
    }

    /// L'écran principal de la session en cours : son nom GDI (s'il est
    /// connu) et son mode courant. `None` sans écran virtuel.
    pub fn primary_screen(&self) -> Option<(String, Mode)> {
        let session = self.session.lock().unwrap();
        let s = session.as_ref()?;
        let slot = s.slots.first()?;
        let observed = s.observed.as_ref().filter(|o| o.mode.width > 0);
        let name = observed
            .map(|o| o.gdi_name.clone())
            .filter(|n| !n.is_empty())
            .or_else(|| slot.gdi_name.clone())
            .or_else(|| s.applied["gdi_name"].as_str().map(str::to_owned))
            .unwrap_or_default();
        Some((name, observed.map_or(slot.target(), |o| o.mode)))
    }

    /// Branche le fil des événements (vue d'ensemble de la console).
    pub fn on_event(&self, sink: EventSink) {
        *self.events.lock().unwrap() = Some(sink);
    }

    fn event(&self, kind: &str, msg: Msg) {
        let sink = self.events.lock().unwrap().clone();
        match sink {
            Some(sink) => sink(kind, msg),
            None => tracing::info!("écran virtuel : {msg}"),
        }
    }

    fn record_path(&self) -> PathBuf {
        self.data_dir.join("display-session.json")
    }

    /// Note sur disque les écrans créés (le principal en premier).
    fn write_record(&self, guids: &[[u8; 16]]) {
        let Some(first) = guids.first() else { return };
        let record = Record {
            guid: hex::encode(first),
            guids: if guids.len() > 1 { guids.iter().map(hex::encode).collect() } else { Vec::new() },
        };
        if let Ok(bytes) = serde_json::to_vec(&record) {
            let _ = crate::durable::write(&self.record_path(), bytes);
        }
    }

    fn hdr_path(&self) -> PathBuf {
        self.data_dir.join("hdr-session.json")
    }

    fn read_hdr_records(&self) -> Vec<HdrRecord> {
        std::fs::read_to_string(self.hdr_path())
            .ok()
            .and_then(|t| serde_json::from_str::<HdrRecords>(&t).ok())
            .map(|r| r.screens)
            .unwrap_or_default()
    }

    /// Écrit les états d'origine (fichier retiré quand il n'en reste aucun).
    fn write_hdr_records(&self, screens: Vec<HdrRecord>) {
        if screens.is_empty() {
            let _ = std::fs::remove_file(self.hdr_path());
        } else if let Ok(bytes) = serde_json::to_vec(&HdrRecords { screens }) {
            let _ = crate::durable::write(&self.hdr_path(), bytes);
        }
    }

    /// Passe les écrans `targets` au HDR voulu (un seul appel à l'agent, qui
    /// attend la confirmation de Windows), avec, pour un écran en HDR, le
    /// profil de couleur généré pour l'écran de l'appareil et le blanc du
    /// bureau (`icc.rs`). Note l'état d'origine de chacun (HDR, profil par
    /// défaut, blanc) avant d'y toucher, et le retire une fois tout remis.
    /// `restoring` : remise de l'état d'origine (fin de session, reprise).
    /// Écrit au journal une ligne par écran, et une pour la couleur posée.
    /// Un échec de l'agent laisse les écrans comme ils sont (et les états
    /// d'origine notés).
    fn apply_hdr(&self, targets: &[HdrTarget], restoring: bool) -> Vec<HdrDone> {
        if targets.is_empty() {
            return Vec::new();
        }
        let mut records = self.read_hdr_records();
        let noted = |records: &[HdrRecord], guid: &[u8; 16]| records.iter().find(|r| r.guid == hex::encode(guid)).cloned();
        let gamma22 = self.settings.lock().unwrap().hdr_desktop_gamma == DesktopGamma::Gamma22;
        let dir = self.data_dir.join("display");
        let kept = *self.hdr_way.lock().unwrap();
        // Une voie gardée plus loin : celles d'avant sont faites sans attendre.
        let quick = |w: hdr::Way| kept.is_some_and(|k| k > w);
        let mut asks = Vec::new();
        // Notre profil associé dans la portée du compte, à retirer d'abord
        // (rang de la demande, remise de fin ou profil remplacé).
        let mut user_undo: Vec<(usize, hdr::UserAsk)> = Vec::new();
        for (i, t) in targets.iter().enumerate() {
            let color = t.color.clone().or_else(|| noted(&records, &t.guid).and_then(|r| r.color));
            let apply = match t.luminance.filter(|_| t.want && !restoring) {
                Some(lum) => {
                    let bytes = icc::profile(&lum, gamma22);
                    let path = dir.join(icc::file_name(t.created.target, &bytes));
                    match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, &bytes)) {
                        Ok(()) => Some(hdr::ColorApply {
                            profile: path,
                            sdr_white: lum.sdr_white,
                            max: lum.max,
                            full_frame: Some(lum.full_frame),
                            replace: color.as_ref().map(|c| c.installed.clone()),
                        }),
                        Err(e) => {
                            tracing::warn!("profil de couleur HDR non écrit ({}) : {e}", path.display());
                            None
                        }
                    }
                }
                None => None,
            };
            // Couleur remise quand l'écran repasse en SDR, ou à la remise.
            let undo = restoring || !t.want || apply.is_some();
            if let Some(c) = color.as_ref().filter(|_| undo)
                && let Some(u) = &c.user
            {
                user_undo.push((
                    i,
                    hdr::UserAsk { created: t.created, profile: c.installed.clone(), restore: true, original: u.original.clone(), expect: None },
                ));
            }
            let restore = color.filter(|_| restoring || !t.want);
            let wait_ms = quick(hdr::Way::System).then_some(0);
            asks.push(hdr::HdrAsk { created: t.created, on: t.want, apply, restore, toggle: false, expect: None, wait_ms });
        }
        if !user_undo.is_empty() {
            let request = hdr::UserRequest { screens: user_undo.iter().map(|(_, a)| a.clone()).collect(), wait_ms: 0 };
            let results = self.backend.hdr_user(&request).map_err(|e| format!("{e:#}"));
            for (k, (i, a)) in user_undo.iter().enumerate() {
                let t = &targets[*i];
                let name = t.name.clone().unwrap_or_else(|| format!("virtuel {}", t.slot + 1));
                match results.as_ref().map(|r| r.get(k)) {
                    Ok(Some(u)) if u.restored => tracing::info!("écran {name} : profil {} retiré de la portée du compte de l'utilisateur", a.profile),
                    other => {
                        let why = match other {
                            Ok(Some(u)) => u.error.clone().unwrap_or_else(|| "raison inconnue".into()),
                            Ok(None) => "pas de réponse".into(),
                            Err(e) => e.clone(),
                        };
                        tracing::warn!("écran {name} : profil {} pas encore retiré de la portée du compte de l'utilisateur ({why})", a.profile);
                        // Rien n'est remis tant que le compte n'est pas fait : l'état d'origine reste noté.
                        asks[*i].restore = None;
                    }
                }
            }
        }
        let seen = match self.backend.set_hdr(&asks) {
            Ok(seen) => seen,
            Err(e) => {
                for t in targets {
                    let name = t.name.clone().unwrap_or_else(|| format!("virtuel {}", t.slot + 1));
                    tracing::warn!("écran {name} : HDR demandé {}, non changé ({e:#})", if t.want { "oui" } else { "non" });
                }
                return Vec::new();
            }
        };
        let mut seen = seen;
        let ladder = if restoring { Ladder::new(targets.len()) } else { self.hdr_ladder(targets, &asks, &mut seen, kept) };
        let mut done = Vec::new();
        for (i, ((t, ask), seen)) in targets.iter().zip(&asks).zip(seen).enumerate() {
            let name = t.name.clone().or_else(|| seen.gdi_name.clone()).unwrap_or_else(|| format!("virtuel {}", t.slot + 1));
            // Écran introuvable (déjà retiré) : son état d'origine reste noté.
            if !seen.read {
                tracing::warn!("écran {name} : HDR illisible, rien de changé ({})", seen.error.as_deref().unwrap_or("écran introuvable"));
                continue;
            }
            let record = noted(&records, &t.guid);
            let original = t.original.or_else(|| record.as_ref().map(|r| r.original)).unwrap_or(seen.before);
            let known = ask.restore.clone().or_else(|| t.color.clone()).or_else(|| record.and_then(|r| r.color));
            let color_seen = seen.color.clone().unwrap_or_default();
            // La couleur qui reste à remettre après ce passage.
            let color = match (&ask.apply, &ask.restore) {
                (Some(_), _) => match color_seen.installed.clone() {
                    // Notre profil posé : l'état d'avant est celui noté, sinon celui que l'agent a lu.
                    Some(installed) => Some(hdr::ColorOriginal {
                        installed,
                        profile: known.as_ref().map_or_else(
                            || color_seen.original_profile.clone().filter(|p| !p.starts_with("KyberNow-HDR-")),
                            |k| k.profile.clone(),
                        ),
                        sdr_white: known.as_ref().map_or(color_seen.original_white, |k| k.sdr_white),
                        // Associé aussi dans la portée du compte (voie `User`).
                        user: ladder.user[i].as_ref().map(|u| hdr::UserColor {
                            original: known.as_ref().and_then(|k| k.user.clone()).map_or_else(
                                || u.original.clone().filter(|p| !p.starts_with("KyberNow-HDR-")),
                                |k| k.original,
                            ),
                        }),
                    }),
                    None => known,
                },
                (None, Some(_)) if color_seen.restored => None,
                _ => known,
            };
            // Vérification : ce que Windows annonce aux jeux, comparé aux
            // valeurs de l'écran de l'appareil.
            let check = t.luminance.filter(|_| t.want && !restoring).map(|lum| hdr::HdrCheck {
                way: ladder.way[i],
                tries: ladder.tries[i].clone(),
                ..hdr::check(&lum, &seen)
            });
            records.retain(|r| r.guid != hex::encode(t.guid));
            if seen.active != original || color.is_some() {
                records.push(HdrRecord { guid: hex::encode(t.guid), original, created: t.created, color: color.clone(), check: check.clone() });
            }
            if restoring {
                if seen.active == t.want {
                    tracing::info!("écran {name} : HDR remis comme avant la session ({})", if t.want { "HDR" } else { "SDR" });
                } else {
                    tracing::warn!("écran {name} : HDR d'avant la session pas encore remis ({})", seen.error.as_deref().unwrap_or("Windows ne l'a pas confirmé"));
                }
            } else if seen.active == t.want {
                tracing::info!("{}", hdr::log_line(&name, t.want, &seen));
            } else {
                tracing::warn!("{}", hdr::log_line(&name, t.want, &seen));
            }
            match (&ask.restore, &seen.color) {
                (Some(r), Some(c)) if c.restored => {
                    tracing::info!("écran {name} : profil {} retiré, profil et blanc du bureau d'avant remis", r.installed)
                }
                (Some(r), Some(c)) => tracing::warn!(
                    "écran {name} : profil {} pas encore retiré ({})",
                    r.installed,
                    c.error.as_deref().unwrap_or("raison inconnue")
                ),
                _ => {}
            }
            let luminance = match (&ask.apply, t.luminance) {
                (Some(_), Some(lum)) if seen.active => {
                    let line = hdr::color_line(&name, &lum, gamma22, &seen);
                    if color_seen.installed.is_some() && color_seen.error.is_none() {
                        tracing::info!("{line}");
                    } else {
                        tracing::warn!("{line}");
                    }
                    Some(lum)
                }
                _ => None,
            };
            if let Some(c) = &check {
                let line = hdr::check_line(&name, c);
                if c.status == hdr::CheckStatus::Ok { tracing::info!("{line}") } else { tracing::warn!("{line}") }
            }
            done.push(HdrDone { slot: t.slot, active: seen.active, original, luminance, color, check, toggled: ladder.toggled[i] });
        }
        self.write_hdr_records(records);
        done
    }

    /// Les voies (`hdr::Way`), dans l'ordre, pour les écrans dont `GetDesc1`
    /// ne suit pas le profil posé : profil associé pour tout l'ordinateur
    /// (déjà fait par `set_hdr`), puis aussi dans la portée du compte de
    /// l'utilisateur, puis HDR coupé et remis ; 2 s d'attente chacune
    /// (aucune pour les voies d'avant une voie gardée). Une ligne de
    /// journal par voie ; la première qui marche est gardée. Met à jour `seen`.
    fn hdr_ladder(&self, targets: &[HdrTarget], asks: &[hdr::HdrAsk], seen: &mut [hdr::HdrSeen], kept: Option<hdr::Way>) -> Ladder {
        use hdr::{CheckStatus, Try, Way};
        let n = targets.len();
        let mut ladder = Ladder::new(n);
        let quick = |w: Way| kept.is_some_and(|k| k > w);
        // Les écrans à vérifier : HDR voulu et en place, notre profil posé.
        let wanted: Vec<Option<hdr::ScreenLuminance>> = (0..n)
            .map(|i| {
                let installed = seen[i].color.as_ref().is_some_and(|c| c.installed.is_some());
                targets[i].luminance.filter(|_| targets[i].want && asks[i].apply.is_some() && seen[i].read && seen[i].active && installed)
            })
            .collect();
        let status = |i: usize, seen: &[hdr::HdrSeen]| wanted[i].map(|lum| hdr::check(&lum, &seen[i]).status);
        let names: Vec<String> = (0..n)
            .map(|i| {
                let t = &targets[i];
                t.name.clone().or_else(|| seen[i].gdi_name.clone()).unwrap_or_else(|| format!("virtuel {}", t.slot + 1))
            })
            .collect();
        for i in 0..n {
            if let Some(lum) = wanted[i] {
                let t = Try { way: Way::System, seen: seen[i].luminance, quick: quick(Way::System), error: None };
                let defaults = seen[i].color.as_ref().and_then(|c| c.system_default.clone()).unwrap_or_else(|| "aucun".into());
                let line = hdr::try_line(&names[i], &t, lum.max, &format!(" (profil par défaut relu : {defaults})"));
                ladder.tries[i].push(t);
                if status(i, seen) == Some(CheckStatus::Ok) {
                    ladder.way[i] = Some(Way::System);
                    tracing::info!("{line}");
                } else {
                    tracing::warn!("{line}");
                }
            }
        }
        let failing = |seen: &[hdr::HdrSeen]| (0..n).filter(|&i| status(i, seen) == Some(CheckStatus::Profile)).collect::<Vec<_>>();
        // Voie `User` : l'agent lancé avec le compte de l'utilisateur.
        let idx = failing(seen);
        if !idx.is_empty() {
            let request = hdr::UserRequest {
                screens: idx
                    .iter()
                    .map(|&i| hdr::UserAsk {
                        created: targets[i].created,
                        profile: seen[i].color.as_ref().and_then(|c| c.installed.clone()).unwrap_or_default(),
                        restore: false,
                        original: None,
                        expect: wanted[i],
                    })
                    .collect(),
                wait_ms: if quick(Way::User) { 0 } else { CHECK_WAIT_MS },
            };
            let results = self.backend.hdr_user(&request).map_err(|e| format!("{e:#}"));
            for (k, &i) in idx.iter().enumerate() {
                let u = match &results {
                    Ok(r) => r.get(k).cloned().ok_or_else(|| "pas de réponse".to_string()),
                    Err(e) => Err(e.clone()),
                };
                let (t, extra) = match u {
                    Ok(u) => {
                        if u.luminance.is_some() {
                            seen[i].luminance = u.luminance;
                            seen[i].red_primary = u.red_primary.or(seen[i].red_primary);
                        }
                        let scope = match u.scope.as_deref() {
                            Some("user") => "celle du compte",
                            Some(_) => "celle de l'ordinateur",
                            None => "inconnue",
                        };
                        let extra = format!(
                            " (portée que Windows applique pour ce compte : {scope} ; profil par défaut du compte avant : {}, après : {})",
                            u.original.as_deref().unwrap_or("aucun"),
                            u.default_after.as_deref().unwrap_or("aucun")
                        );
                        let t = Try { way: Way::User, seen: u.luminance, quick: quick(Way::User), error: u.error.clone() };
                        if u.associated {
                            ladder.user[i] = Some(u);
                        }
                        (t, extra)
                    }
                    Err(e) => (Try { way: Way::User, seen: None, quick: false, error: Some(e) }, String::new()),
                };
                let line = hdr::try_line(&names[i], &t, wanted[i].map_or(0.0, |l| l.max), &extra);
                ladder.tries[i].push(t);
                if status(i, seen) == Some(CheckStatus::Ok) {
                    ladder.way[i] = Some(Way::User);
                    tracing::info!("{line}");
                } else {
                    tracing::warn!("{line}");
                }
            }
        }
        // Voie `Toggle` : HDR coupé puis remis, le profil déjà associé.
        let idx = failing(seen);
        if !idx.is_empty() {
            let toggle: Vec<hdr::HdrAsk> = idx
                .iter()
                .map(|&i| hdr::HdrAsk {
                    created: targets[i].created,
                    on: true,
                    apply: None,
                    restore: None,
                    toggle: true,
                    expect: wanted[i],
                    wait_ms: None,
                })
                .collect();
            let results = self.backend.set_hdr(&toggle).map_err(|e| format!("{e:#}"));
            for (k, &i) in idx.iter().enumerate() {
                let t = match results.as_ref().map(|r| r.get(k)) {
                    Ok(Some(s2)) => {
                        ladder.toggled[i] = true;
                        seen[i].active = s2.active;
                        seen[i].luminance = s2.luminance;
                        seen[i].red_primary = s2.red_primary.or(seen[i].red_primary);
                        seen[i].sdr_white = s2.sdr_white.or(seen[i].sdr_white);
                        if !s2.active {
                            seen[i].error = s2.error.clone().or_else(|| Some("HDR pas remis après la coupure".into()));
                        }
                        let error = (!s2.active).then(|| seen[i].error.clone()).flatten();
                        Try { way: Way::Toggle, seen: s2.luminance.filter(|_| s2.active), quick: false, error }
                    }
                    Ok(None) => Try { way: Way::Toggle, seen: None, quick: false, error: Some("pas de réponse".into()) },
                    Err(e) => Try { way: Way::Toggle, seen: None, quick: false, error: Some(e.clone()) },
                };
                let line = hdr::try_line(&names[i], &t, wanted[i].map_or(0.0, |l| l.max), "");
                ladder.tries[i].push(t);
                if status(i, seen) == Some(CheckStatus::Ok) {
                    ladder.way[i] = Some(Way::Toggle);
                    tracing::info!("{line}");
                } else {
                    tracing::warn!("{line}");
                }
            }
        }
        // La voie qui a marché est gardée (la plus loin, s'il y a plusieurs écrans).
        if let Some(found) = ladder.way.iter().flatten().max().copied()
            && kept != Some(found)
        {
            tracing::info!("HDR : voie « {} » gardée pour les sessions suivantes tant qu'Admin tourne", found.label());
            *self.hdr_way.lock().unwrap() = Some(found);
        }
        ladder
    }

    /// Reporte le résultat d'`apply_hdr` sur les écrans de la session ; vrai
    /// si un écran secondaire a changé (sa capture WGC suit le format de
    /// l'écran à son lancement : elle est à relancer).
    fn store_hdr(slots: &mut [Slot], done: &[HdrDone]) -> bool {
        let mut secondary = false;
        for d in done {
            let Some(slot) = slots.get_mut(d.slot) else { continue };
            secondary |= d.slot > 0 && (slot.hdr != d.active || d.toggled);
            slot.hdr = d.active;
            slot.hdr_original = Some(d.original);
            slot.luminance = d.luminance;
            slot.color = d.color.clone();
            slot.check = d.check.clone();
        }
        secondary
    }

    /// `POST /api/stream/hdr` : passe les écrans de la session de `device` au
    /// HDR de `hdr` (dans l'ordre de `screens` de `prepare`, avec les valeurs
    /// de l'écran de l'appareil) ; rend le HDR obtenu pour chacun, `None` si
    /// l'écran virtuel n'est pas le sien.
    pub fn set_session_hdr(&self, device: &str, hdr: &[HdrWish]) -> Option<Vec<bool>> {
        let _op = self.ops.lock().unwrap();
        let targets = {
            let session = self.session.lock().unwrap();
            let s = session.as_ref().filter(|s| s.device.as_deref() == Some(device))?;
            hdr_targets(&s.slots, hdr, true)
        };
        let done = self.apply_hdr(&targets, false);
        let mut session = self.session.lock().unwrap();
        let s = session.as_mut()?;
        if Self::store_hdr(&mut s.slots, &done) {
            let screens = wgc_screens(&s.slots);
            drop(session);
            self.start_wgc(&screens);
            return self.session.lock().unwrap().as_ref().map(|s| s.started().hdr);
        }
        Some(s.started().hdr)
    }

    /// HDR de l'écran principal du PC (session sans écran virtuel) : rien
    /// n'est changé, faux s'il est illisible.
    pub fn display_hdr(&self) -> bool {
        let on = match self.backend.display_hdr() {
            Ok(seen) => {
                tracing::info!("{}", hdr::log_line(seen.gdi_name.as_deref().unwrap_or("principal"), true, &seen));
                seen.active
            }
            Err(e) => {
                tracing::warn!("HDR de l'écran de l'ordinateur illisible : {e:#}");
                false
            }
        };
        *self.display_hdr_seen.lock().unwrap() = Some((Instant::now(), on));
        on
    }

    /// Comme `display_hdr`, lu au plus une fois toutes les 30 s (`reason`
    /// `display` de `GET /api/stream/info`, que les apps demandent toutes les 8 s).
    pub fn display_hdr_cached(&self) -> bool {
        if let Some((at, on)) = *self.display_hdr_seen.lock().unwrap()
            && at.elapsed() < DISPLAY_HDR_CACHE
        {
            return on;
        }
        self.display_hdr()
    }

    fn pointer_path(&self) -> PathBuf {
        self.data_dir.join("pointer-size-session.json")
    }

    fn read_pointer_records(&self) -> PointerRecords {
        std::fs::read_to_string(self.pointer_path()).ok().and_then(|t| PointerRecords::parse(&t)).unwrap_or_default()
    }

    /// Écrit les fiches (fichier retiré quand il n'en reste aucune).
    fn write_pointer_records(&self, records: &PointerRecords) {
        if records.users.is_empty() {
            let _ = std::fs::remove_file(self.pointer_path());
        } else if let Ok(bytes) = serde_json::to_vec(records) {
            let _ = crate::durable::write(&self.pointer_path(), bytes);
        }
    }

    /// Session à plusieurs écrans : pointeur agrandi juste assez pour que
    /// Windows le dessine lui-même sur chaque écran virtuel (voir
    /// `cursor.rs`). La taille d'origine est lue et notée pour ce compte
    /// avant tout changement (une fiche restée d'une session interrompue
    /// garde la vraie taille d'origine).
    fn enlarge_pointer(&self, min_scale: u32) {
        if !self.backend.windows_workarounds() {
            return;
        }
        let _pointer = self.pointer.lock().unwrap();
        self.pointer_in_use.store(true, Ordering::SeqCst);
        let (step, base) = pointer_step(min_scale);
        let mut records = self.read_pointer_records();
        let (sid, noted) = match self.backend.read_pointer() {
            Ok((sid, record)) => {
                let noted = !records.users.contains_key(&sid);
                if noted {
                    records.users.insert(sid.clone(), record);
                    self.write_pointer_records(&records);
                }
                (sid, noted)
            }
            Err(e) => {
                tracing::warn!("pointeur de Windows non agrandi : taille d'origine illisible ({e:#})");
                return;
            }
        };
        match self.backend.enlarge_pointer(step, base) {
            Ok(v) if v["changed"].as_bool() == Some(true) => {
                tracing::info!(
                    "pointeur de Windows agrandi pour les écrans virtuels : cran {step} (base {base} px, échelle la plus petite {min_scale} %), par {}, base relue {} ; flèche dessinée avant : {}, après : {} ; avant : base {} px",
                    v["method"],
                    v["registry_base"],
                    shown_label(&v["shown_before"]),
                    shown_label(&v["shown_after"]),
                    records.users.get(&sid).and_then(|r| r.previous_base).unwrap_or(32)
                );
            }
            Ok(v) => {
                // Rien changé : rien à rendre.
                if noted {
                    records.users.remove(&sid);
                    self.write_pointer_records(&records);
                }
                tracing::info!("pointeur de Windows déjà assez grand pour les écrans virtuels (base {} px)", v["base"]);
            }
            // La fiche reste : l'agent a pu changer la taille avant d'échouer.
            Err(e) => tracing::warn!("pointeur de Windows non agrandi : {e:#}"),
        }
    }

    /// Lance la capture WGC des écrans secondaires et écrit au journal ce
    /// qu'elle donne pour chacun ; un écran sans elle garde la duplication.
    fn start_wgc(&self, screens: &[(String, u32)]) {
        if !self.backend.windows_workarounds() {
            return;
        }
        for (gdi_name, result) in self.backend.start_wgc(screens) {
            match result {
                Ok(v) => {
                    tracing::info!(
                        "écran {gdi_name} : capture par Windows Graphics Capture (compte de l'utilisateur), {} × {}, pointeur {}, bordure jaune {}, {}",
                        v["width"],
                        v["height"],
                        if v["cursor_excluded"].as_bool() == Some(false) { "dans l'image (Windows ne permet pas de l'exclure)" } else { "exclu de l'image" },
                        if v["border_required"].as_bool() == Some(true) { "imposée par Windows" } else { "refusée" },
                        match (v["first_frame"].as_bool() == Some(true), v["restarts"].as_u64().unwrap_or(0)) {
                            (true, 0) => "première image reçue de Windows".to_string(),
                            (true, n) => format!("première image reçue de Windows après {n} relance(s) de la capture"),
                            (false, n) => format!("pas encore d'image de Windows ({n} relance(s) de la capture)"),
                        }
                    );
                }
                Err(e) => tracing::warn!("écran {gdi_name} : capture WGC indisponible, la duplication reste ({e:#})"),
            }
        }
    }

    /// Remet la taille du pointeur notée par `enlarge_pointer` pour le
    /// compte connecté à la console, s'il y en a une : fin de session,
    /// reprise après plantage, et au repos tant qu'elle n'est pas rendue
    /// (`retry_pointer`). La fiche d'un autre compte attend qu'il se connecte.
    fn restore_pointer(&self) {
        let _pointer = self.pointer.lock().unwrap();
        self.restore_pointer_locked();
    }

    fn restore_pointer_locked(&self) {
        let mut records = self.read_pointer_records();
        if records.users.is_empty() {
            let _ = std::fs::remove_file(self.pointer_path());
            return;
        }
        let Some(sid) = self.backend.console_user() else { return };
        let key = if records.users.contains_key(&sid) { sid.clone() } else { String::new() };
        let Some(record) = records.users.get(&key).copied() else { return };
        match self.backend.restore_pointer(&sid, record) {
            Ok(v) => {
                records.users.remove(&key);
                self.write_pointer_records(&records);
                *self.pointer_retry_after.lock().unwrap() = None;
                tracing::info!(
                    "taille du pointeur de Windows rendue : base {} px, par {}, base relue {}, flèche dessinée : {}",
                    v["base"],
                    v["method"],
                    v["registry_base"],
                    shown_label(&v["shown_after"])
                );
                if v["shown_ok"].as_bool() == Some(false) {
                    tracing::warn!("la flèche reste dessinée plus grande que la base rendue (jeu de pointeurs personnalisé, ou taille pas encore rechargée par Windows)");
                }
            }
            Err(e) => {
                *self.pointer_retry_after.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
                tracing::warn!("taille du pointeur de Windows pas encore rendue : {e:#}");
            }
        }
    }

    /// Au repos (fil à part, toutes les 10 s) : une taille de pointeur restée
    /// à rendre l'est dès que son compte est connecté, sans retarder les
    /// sessions ; jamais pendant une session à plusieurs écrans.
    pub fn retry_pointer(&self) {
        if !self.pointer_path().exists() || self.pointer_in_use.load(Ordering::SeqCst) {
            return;
        }
        if self.pointer_retry_after.lock().unwrap().is_some_and(|t| Instant::now() < t) {
            return;
        }
        let _pointer = self.pointer.lock().unwrap();
        if !self.pointer_in_use.load(Ordering::SeqCst) {
            self.restore_pointer_locked();
        }
    }

    fn fail(&self, e: &anyhow::Error) {
        tracing::error!("écran virtuel : {e:#}");
        *self.last_error.lock().unwrap() = Some(format!("{e:#}"));
    }

    /// Après un plantage ou une coupure : retire les écrans et restaure les écrans physiques.
    pub fn recover(&self) {
        self.restore_pointer();
        let Ok(text) = std::fs::read_to_string(self.record_path()) else { return };
        tracing::warn!("session d'écran virtuel interrompue trouvée : restauration des écrans");
        // HDR d'origine remis tant que les écrans existent ; ceux qui ont déjà
        // disparu (chien de garde du pilote) gardent leur état d'origine noté,
        // remis à leur prochaine création.
        let records = self.read_hdr_records();
        if !records.is_empty() {
            let targets: Vec<HdrTarget> = records
                .iter()
                .enumerate()
                .filter_map(|(i, r)| {
                    let guid = <[u8; 16]>::try_from(hex::decode(&r.guid).ok()?.as_slice()).ok()?;
                    Some(HdrTarget {
                        slot: i,
                        guid,
                        created: r.created,
                        name: None,
                        original: Some(r.original),
                        want: r.original,
                        luminance: None,
                        color: r.color.clone(),
                    })
                })
                .collect();
            self.apply_hdr(&targets, true);
        }
        if let Ok(record) = serde_json::from_str::<Record>(&text) {
            for guid in record.guids() {
                let _ = self.backend.remove(guid);
            }
        }
        self.alive.store(false, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(500));
        match self.backend.restore() {
            Ok(()) => {
                let _ = std::fs::remove_file(self.record_path());
            }
            // Les écrans ne sont pas rendus (pas de session console, par
            // exemple) : on garde le fichier pour réessayer au prochain démarrage.
            Err(e) => self.fail(&e),
        }
    }

    /// Démarre (ou reprend) une session à un écran, à `mode`. Un autre mode
    /// remplace la session en cours, sauf qu'une session d'app n'est jamais
    /// remplacée par le déclenchement automatique ni par un essai depuis la
    /// console. `policy` : ce que l'app veut quand le mode change (sinon, le réglage).
    pub fn start(
        &self,
        origin: Origin,
        mode: Mode,
        user: Option<String>,
        device: Option<String>,
        duration: Option<Duration>,
        policy: Option<PolicyChoice>,
    ) -> Result<Value> {
        mode.validate()?;
        let _op = self.ops.lock().unwrap();
        self.start_locked(origin, vec![Screen::single(mode)], &[], user, device, duration, policy).map(|s| s.applied)
    }

    /// Prêt de l'ordinateur (docs/pret.md) : un écran virtuel principal à la
    /// taille de l'appareil de l'ami, les écrans physiques gardés allumés à
    /// sa droite (l'agent de console les couvre), en HDR comme pour un hôte
    /// quand l'ami le demande (`hdr`, docs/hdr.md).
    pub fn start_keeping_others(&self, mode: Mode, device: Option<String>, hdr: HdrWish) -> Result<Started> {
        mode.validate()?;
        let _op = self.ops.lock().unwrap();
        self.keep_others.store(true, Ordering::SeqCst);
        let started = self.start_locked(Origin::App, vec![Screen::single(mode)], &[hdr], None, device, None, None);
        self.keep_others.store(false, Ordering::SeqCst);
        started
    }

    /// Comme `start`, avec un écran virtuel par entrée de `screens`
    /// (`prepare` d'une app multi-écrans), placés comme demandé. L'écran
    /// principal est toujours créé, sinon la session échoue ; un autre écran
    /// que Windows ou le pilote refuse est laissé de côté (`None`).
    pub fn start_screens(
        &self,
        origin: Origin,
        screens: Vec<Screen>,
        user: Option<String>,
        device: Option<String>,
        policy: Option<PolicyChoice>,
    ) -> Result<Started> {
        self.start_screens_hdr(origin, screens, &[], user, device, policy)
    }

    /// Comme `start_screens`, avec le HDR voulu pour chaque écran (`hdr`,
    /// dans l'ordre de `screens`) : les écrans y passent avant les captures
    /// WGC et la réponse (docs/hdr.md) ; `Started::hdr` dit ce qui est en place.
    pub fn start_screens_hdr(
        &self,
        origin: Origin,
        screens: Vec<Screen>,
        hdr: &[HdrWish],
        user: Option<String>,
        device: Option<String>,
        policy: Option<PolicyChoice>,
    ) -> Result<Started> {
        validate_screens(&screens)?;
        let _op = self.ops.lock().unwrap();
        self.start_locked(origin, screens, hdr, user, device, None, policy)
    }

    #[allow(clippy::too_many_arguments)]
    fn start_locked(
        &self,
        origin: Origin,
        layout: Vec<Screen>,
        hdr: &[HdrWish],
        user: Option<String>,
        device: Option<String>,
        duration: Option<Duration>,
        policy: Option<PolicyChoice>,
    ) -> Result<Started> {
        let follow = self.follow.lock().unwrap().take();
        let default_policy = self.settings.lock().unwrap().on_mode_change;
        let mut fixes: Vec<Fix> = Vec::new();
        let mut hdr_changes: Vec<HdrTarget> = Vec::new();
        let kept = {
            let mut session = self.session.lock().unwrap();
            match session.as_mut() {
                Some(s) if s.layout == layout => {
                    s.last_seen = Instant::now();
                    // Une app garde son écran : « Auto » ne la rétrograde pas.
                    if !(s.origin == Origin::App && origin == Origin::Auto) {
                        s.origin = origin;
                        s.until = duration.map(|d| Instant::now() + d);
                    }
                    s.user = user.clone().or(s.user.take());
                    // Un autre appareil : l'image du précédent ne prouve rien.
                    if device.is_some() && device != s.device {
                        s.picture = None;
                        s.picture_from = s.picture_from.map(|_| Instant::now());
                    }
                    s.device = device.clone().or(s.device.take());
                    if let Some(choice) = policy {
                        s.policy = choice.policy();
                    }
                    // « Remettre » dans l'app : la console réessaie, même si
                    // elle avait renoncé face à un jeu qui insistait.
                    if policy == Some(PolicyChoice::Restore) {
                        s.restore_gave_up = false;
                        s.mode_fixes.clear();
                    }
                    // Mêmes écrans redemandés alors qu'un mode a changé : en
                    // politique `restore` (« Remettre » dans l'app), on le remet.
                    if s.effective_policy(default_policy) == ModePolicy::Restore {
                        if let Some(o) = s.observed.as_ref() {
                            for (i, slot) in s.slots.iter().enumerate() {
                                if let Some((mode, gdi)) = o.slot(i) {
                                    if mode.width > 0 && !same_mode(mode, slot.target()) {
                                        fixes.push(Fix { slot: i, gdi_name: gdi.to_string(), from: mode, target: slot.target() });
                                    }
                                }
                            }
                        }
                    }
                    // Une app qui redemande les mêmes écrans dit aussi leur HDR.
                    if origin == Origin::App {
                        hdr_changes = hdr_targets(&s.slots, hdr, true);
                    }
                    Some(s.started())
                }
                Some(s) if s.origin == Origin::App => match origin {
                    // Le fil de surveillance pendant une session d'app : rien à faire.
                    Origin::Auto => return Ok(s.started()),
                    Origin::Test => bail!("un appareil utilise l'écran virtuel : essai impossible pendant sa session"),
                    Origin::App => None,
                },
                _ => None,
            }
        };
        if let Some(started) = kept {
            let now = Instant::now();
            for fix in fixes {
                self.fix_mode(fix, now);
            }
            if hdr_changes.is_empty() {
                return Ok(started);
            }
            let done = self.apply_hdr(&hdr_changes, false);
            let mut session = self.session.lock().unwrap();
            let Some(s) = session.as_mut() else { return Ok(started) };
            let restart = Self::store_hdr(&mut s.slots, &done);
            let (started, screens) = (s.started(), wgc_screens(&s.slots));
            drop(session);
            if restart {
                self.start_wgc(&screens);
            }
            return Ok(started);
        }
        // Autres écrans (un autre appareil prend la main) : on repart de zéro.
        // (Une taille de pointeur restée d'une session interrompue est rendue
        // au repos, par `retry_pointer`, sans retarder celle-ci.)
        self.stop_locked("remplacée par une nouvelle session");
        if self.backend.extends() == extra::Extends::Alone {
            self.retract_locked("une session prend les écrans");
        }
        self.backend.reserve(follow.filter(|_| layout.len() == 1));

        // Identifiants fixes : Windows retrouve la disposition de session
        // enregistrée pour ces écrans (voir topology.rs).
        let begun = Instant::now();
        // Plusieurs écrans : tous rendus par la carte qui capture et encode,
        // fixée avant de les créer (sinon Windows choisit pour chacun).
        if layout.len() > 1 {
            let mut others: Vec<String> = self
                .backend
                .process_names()
                .iter()
                .filter_map(|exe| other_streamer(exe).map(|name| format!("{name} ({exe})")))
                .collect();
            others.dedup();
            if !others.is_empty() {
                tracing::warn!(
                    "autre serveur de streaming en marche : {} ; il pilote lui aussi les écrans de l'ordinateur",
                    others.join(", ")
                );
            }
        }
        // Rang de chaque écran (0 : le principal), créés dans cet ordre.
        let order = slot_order(&layout);
        let mut created_slots: Vec<(usize, usize, [u8; 16], Created)> = Vec::new();
        for slot in 0..order.len() {
            let index = order[slot];
            let guid = slot_guid(slot);
            match self.backend.create(guid, slot, layout[index].mode()) {
                Ok(created) => {
                    created_slots.push((slot, index, guid, created));
                    // Pinguer dès le premier écran : le chien de garde du
                    // pilote est armé à sa création, et la suite (autres
                    // écrans, isolement) peut durer plus que lui.
                    self.alive.store(true, Ordering::SeqCst);
                    self.write_record(&created_slots.iter().map(|p| p.2).collect::<Vec<_>>());
                }
                Err(e) if slot == 0 => {
                    // Le principal, créé le premier, est indispensable.
                    self.fail(&e);
                    let _ = std::fs::remove_file(self.record_path());
                    return Err(e);
                }
                Err(e) => tracing::warn!("écran virtuel {} sur {} non créé : {e:#}", slot + 1, layout.len()),
            }
        }
        // La suite les veut dans l'ordre des rangs, le principal en premier.
        created_slots.sort_by_key(|p| p.0);
        let pending: Vec<(usize, [u8; 16], Created)> =
            created_slots.into_iter().map(|(_, index, guid, created)| (index, guid, created)).collect();
        let asked: Vec<(Created, Screen)> = pending.iter().map(|(index, _, created)| (*created, layout[*index])).collect();
        let keep_others = self.keep_others.load(Ordering::SeqCst);
        let isolated = if keep_others { self.backend.isolate_keeping_others(&asked) } else { self.backend.isolate(&asked) };
        let applied = match isolated {
            Ok(v) => v,
            Err(e) => {
                self.fail(&e);
                for (_, guid, _) in &pending {
                    let _ = self.backend.remove(*guid);
                }
                self.alive.store(false, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(500));
                let _ = self.backend.restore();
                let _ = std::fs::remove_file(self.record_path());
                return Err(e);
            }
        };
        let placed = placed_screens(&applied, &asked.iter().map(|(_, s)| *s).collect::<Vec<_>>());
        // `applied` reste le mode du principal ; les écrans vont dans `screens` de la réponse.
        let mut applied = applied;
        log_notes(&mut applied);
        let min_scale = applied
            .as_object_mut()
            .and_then(|o| o.remove("scales"))
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(Value::as_u64).min()))
            .flatten();
        let gdi_names: Vec<Option<String>> = match applied["screens"].as_array() {
            Some(list) => list.iter().map(|v| v["gdi_name"].as_str().map(str::to_string)).collect(),
            None => vec![applied["gdi_name"].as_str().map(str::to_string)],
        };
        if let Some(o) = applied.as_object_mut() {
            o.remove("screens");
        }
        let mut slots = Vec::new();
        for (i, ((index, guid, created), placed)) in pending.into_iter().zip(placed).enumerate() {
            let gdi_name = gdi_names.get(i).cloned().flatten();
            match placed {
                Some(placed) => slots.push(Slot { guid, created, built: layout[index].mode(), index, placed, gdi_name, announced: None, hdr: false, hdr_original: None, luminance: None, color: None, check: None }),
                None => {
                    tracing::warn!("un écran virtuel n'a pas été activé par le système : retiré");
                    let _ = self.backend.remove(guid);
                }
            }
        }
        self.write_record(&slots.iter().map(|s| s.guid).collect::<Vec<_>>());
        // HDR avant les captures WGC (elles prennent le format de l'écran à
        // leur lancement) et avant la réponse. Sans HDR demandé, rien ne
        // change, sauf un écran qu'une session interrompue a laissé en HDR.
        let pending = self.read_hdr_records();
        let touched = |s: &Slot| pending.iter().any(|r| r.guid == hex::encode(s.guid));
        if hdr.iter().any(Option::is_some) || slots.iter().any(touched) {
            let targets: Vec<HdrTarget> =
                hdr_targets(&slots, hdr, false).into_iter().filter(|t| t.want || touched(&slots[t.slot])).collect();
            let done = self.apply_hdr(&targets, false);
            Self::store_hdr(&mut slots, &done);
        }
        if slots.len() > 1 {
            self.enlarge_pointer(min_scale.map_or(100, |s| s as u32));
            // Écrans secondaires : capture par Windows Graphics Capture (voir wgc.rs).
            self.start_wgc(&wgc_screens(&slots));
        }
        tracing::info!(
            "{} écran(s) virtuel(s) actif(s) ({origin:?}) : {}, prêt(s) en {} ms",
            slots.len(),
            slots.iter().map(|s| format!("{} en ({}, {})", label(s.target()), s.placed.x, s.placed.y)).collect::<Vec<_>>().join(", "),
            begun.elapsed().as_millis()
        );
        let missing = layout.len() - slots.len();
        if missing > 0 {
            self.event("warn", Msg::new("events.screensMissing").with("count", missing).with("requested", layout.len()));
        }
        // Station Mac : macOS changeait encore ses écrans, la veille finira.
        let to_switch_off = applied["to_switch_off"].as_u64().unwrap_or(0) > 0;
        // Ou l'extinction n'était pas sûre : la session continue ainsi.
        let kept_on = !applied["kept_on"].is_null();
        if kept_on {
            self.event("warn", Msg::new("events.displaysKeptOn"));
        }
        *self.last_error.lock().unwrap() = None;
        self.backend.watch(&slots.iter().map(|s| s.created).collect::<Vec<_>>());
        let session = Session {
            origin,
            layout,
            slots,
            user,
            device,
            started_at: now_secs(),
            last_seen: Instant::now(),
            until: duration.map(|d| Instant::now() + d),
            applied,
            observed: None,
            others_since: None,
            resized_at: None,
            to_switch_off,
            picture: None,
            picture_from: (origin == Origin::App && !keep_others).then(Instant::now),
            last_reisolate: None,
            policy: policy.and_then(PolicyChoice::policy),
            last_mode_fix: None,
            mode_fixes: Vec::new(),
            restore_gave_up: false,
            reisolations: Vec::new(),
            reisolate_failures: 0,
            reisolate_gave_up: kept_on,
            keep_others,
        };
        let started = session.started();
        *self.session.lock().unwrap() = Some(session);
        Ok(started)
    }

    /// Signal de vie d'un appareil. Vrai si l'écran virtuel en place est le
    /// sien : un appareil dont l'écran a été remplacé par celui d'un autre
    /// l'apprend ainsi, au lieu de le redemander sans fin.
    /// `policy` : celle du profil choisi en ce moment dans l'app.
    pub fn heartbeat(&self, device: Option<&str>, policy: Option<PolicyChoice>) -> bool {
        match self.session.lock().unwrap().as_mut() {
            Some(s) => {
                let owner = match (device, s.device.as_deref()) {
                    (Some(d), Some(owner)) => d == owner,
                    _ => true,
                };
                if owner {
                    s.last_seen = Instant::now();
                    if let Some(choice) = policy {
                        s.policy = choice.policy();
                    }
                }
                owner
            }
            None => false,
        }
    }

    /// Politique en vigueur pour la session en cours.
    pub fn policy(&self) -> Option<ModePolicy> {
        let default = self.settings.lock().unwrap().on_mode_change;
        self.session.lock().unwrap().as_ref().map(|s| s.effective_policy(default))
    }

    /// Remet le mode de la session sur un écran virtuel (politique `restore`).
    /// Si Windows garde un autre mode, celui-ci devient la référence de
    /// l'écran pour le reste de la session : une remise au plus, jamais de
    /// boucle (chaque changement de mode coupe la capture de l'écran).
    fn fix_mode(&self, fix: Fix, now: Instant) {
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            s.last_mode_fix = Some(now);
        }
        tracing::info!("écran virtuel {} : remise du mode, {} → {}", fix.gdi_name, label(fix.from), label(fix.target));
        match self.backend.set_mode(&fix.gdi_name, fix.target) {
            Ok(got) if same_mode(got, fix.target) => tracing::info!("écran virtuel {} : remis en {}", fix.gdi_name, label(fix.target)),
            Ok(got) => {
                tracing::warn!(
                    "écran virtuel {} : Windows garde {} au lieu de {}, accepté pour le reste de la session",
                    fix.gdi_name,
                    label(got),
                    label(fix.target)
                );
                if got.width > 0 {
                    if let Some(slot) = self.session.lock().unwrap().as_mut().and_then(|s| s.slots.get_mut(fix.slot)) {
                        slot.placed = slot.placed.at(got, slot.placed.x, slot.placed.y);
                        slot.announced = None;
                    }
                }
            }
            Err(e) => self.fail(&e),
        }
    }

    /// `follow` de `prepare`, pour la session qui commence ensuite.
    pub fn set_follow(&self, follow: Option<Follow>) {
        *self.follow.lock().unwrap() = follow;
    }

    /// Ce que l'écran de `device` sait faire.
    pub fn ability(&self, device: &str) -> Ability {
        let session = self.session.lock().unwrap();
        let own = session.as_ref().filter(|s| s.slots.len() == 1 && !s.keep_others && s.device.as_deref() == Some(device));
        match own {
            Some(_) if self.backend.resizes() => Ability::Live,
            Some(s) => Ability::OnRequest(self.backend.known_sizes(s.slots[0].built)),
            None => Ability::None,
        }
    }

    /// `POST /api/stream/resize` : l'écran de la session de `device` à `mode`,
    /// sans le refaire. En cas de refus, il reprend son mode d'avant.
    /// `None` : l'écran en place n'est pas celui de cet appareil.
    pub fn resize(&self, device: &str, mode: Mode) -> Result<Option<Resize>> {
        mode.validate()?;
        if let Some(answer) = self.resize_refused(device, mode) {
            return Ok(answer);
        }
        // Avant le verrou : des demandes en rafale ne font pas la queue.
        {
            let mut last = self.last_resize.lock().unwrap();
            if last.is_some_and(|t| t.elapsed() < RESIZE_GAP) {
                return Ok(Some(Resize::TooSoon));
            }
            *last = Some(Instant::now());
        }
        let done = self.resize_now(device, mode);
        *self.last_resize.lock().unwrap() = Some(Instant::now());
        done
    }

    /// Ce que `resize` répond sans toucher à l'écran ; `None` : à lui de le changer.
    fn resize_refused(&self, device: &str, mode: Mode) -> Option<Option<Resize>> {
        if !self.owned_by(device) {
            return Some(None);
        }
        let possible = match self.ability(device) {
            Ability::Live => self.backend.has_room(mode.width, mode.height),
            Ability::OnRequest(sizes) => sizes.contains(&(mode.width, mode.height)),
            Ability::None => false,
        };
        (!possible).then_some(Some(Resize::Rebuild))
    }

    fn resize_now(&self, device: &str, mode: Mode) -> Result<Option<Resize>> {
        // La veille passe son tour : elle prendrait ce changement pour celui d'un jeu.
        let _op = self.ops.lock().unwrap();
        // La session a pu changer pendant l'attente.
        if let Some(answer) = self.resize_refused(device, mode) {
            return Ok(answer);
        }
        let (before, name) = {
            let session = self.session.lock().unwrap();
            let Some(s) = session.as_ref() else { return Ok(None) };
            let slot = &s.slots[0];
            let name = slot.gdi_name.clone().or_else(|| s.applied["gdi_name"].as_str().map(str::to_owned)).unwrap_or_default();
            (slot.target(), name)
        };
        let begun = Instant::now();
        let refused = match self.backend.set_mode(&name, mode) {
            Ok(got) if (got.width, got.height) == (mode.width, mode.height) => {
                self.resized(got);
                tracing::info!("écran virtuel : {} → {}, en {} ms", label(before), label(got), begun.elapsed().as_millis());
                return Ok(Some(Resize::Changed(got)));
            }
            Ok(got) => format!("{} obtenu au lieu de {}", label(got), label(mode)),
            // macOS ne répond pas : l'écran a gardé sa taille, rien d'autre ne lui est demandé.
            Err(e) if is_frozen(&e) => {
                tracing::warn!("écran virtuel : {} refusé, macOS ne répond pas ; {} gardé", label(mode), label(before));
                return Ok(Some(Resize::Failed(before, format!("{e:#}"))));
            }
            Err(e) => format!("{e:#}"),
        };
        tracing::warn!("écran virtuel : {} refusé ({refused}), retour à {}", label(mode), label(before));
        if let Err(e) = self.backend.set_mode(&name, before) {
            // La veille annonce l'écran perdu, l'app le redemande.
            self.fail(&e);
        }
        Ok(Some(Resize::Failed(before, refused)))
    }

    /// Le nouveau mode devient celui de la session : la politique `restore`
    /// et une reprise s'y tiennent.
    fn resized(&self, mode: Mode) {
        let mut session = self.session.lock().unwrap();
        let Some(s) = session.as_mut() else { return };
        let slot = &mut s.slots[0];
        slot.placed = slot.placed.at(mode, slot.placed.x, slot.placed.y);
        slot.announced = None;
        let index = slot.index;
        s.layout[index] = s.layout[index].at(mode, s.layout[index].x, s.layout[index].y);
        for (key, value) in [("width", mode.width), ("height", mode.height), ("refresh", mode.refresh)] {
            s.applied[key] = json!(value);
        }
        s.observed = None;
        s.others_since = None;
        s.resized_at = Some(Instant::now());
        s.last_seen = Instant::now();
    }

    /// L'écran virtuel en place a-t-il été créé pour cet appareil ?
    pub fn owned_by(&self, device: &str) -> bool {
        self.session.lock().unwrap().as_ref().is_some_and(|s| s.device.as_deref() == Some(device))
    }

    /// L'écran virtuel en place passe à un autre appareil avec la session : il
    /// n'est ni retiré ni refait (docs/envoyer.md).
    pub fn give(&self, from: &str, to: &str) {
        if let Some(s) = self.session.lock().unwrap().as_mut().filter(|s| s.device.as_deref() == Some(from)) {
            s.device = Some(to.to_string());
            s.last_seen = Instant::now();
            // L'image du nouveau est à venir : rien à conclure de celle de l'ancien.
            (s.picture, s.picture_from) = (None, None);
        }
    }

    /// Les écrans de la session en place.
    pub fn screens_in_use(&self) -> usize {
        self.session.lock().unwrap().as_ref().map_or(0, |s| s.slots.len())
    }

    pub fn stop(&self, reason: &str) {
        let _op = self.ops.lock().unwrap();
        self.stop_locked(reason);
    }

    fn stop_locked(&self, reason: &str) {
        let Some(session) = self.session.lock().unwrap().take() else { return };
        tracing::info!("fin de l'écran virtuel : {reason}");
        self.backend.unwatch();
        self.backend.stop_wgc();
        // HDR, profil et blanc d'avant la session, tant que les écrans existent.
        let restore: Vec<HdrTarget> = session
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let original = s.hdr_original?;
                (original != s.hdr || s.color.is_some()).then(|| HdrTarget {
                    slot: i,
                    guid: s.guid,
                    created: s.created,
                    name: s.gdi_name.clone(),
                    original: Some(original),
                    want: original,
                    luminance: None,
                    color: s.color.clone(),
                })
            })
            .collect();
        self.apply_hdr(&restore, true);
        for slot in &session.slots {
            if let Err(e) = self.backend.remove(slot.guid) {
                self.fail(&e);
            }
        }
        self.alive.store(false, Ordering::SeqCst);
        self.pointer_in_use.store(false, Ordering::SeqCst);
        self.restore_pointer();
        std::thread::sleep(Duration::from_millis(500));
        match self.backend.restore() {
            // Le fichier de session reste tant que les écrans ne sont pas
            // rendus : le prochain démarrage réessaiera.
            Ok(()) => {
                let _ = std::fs::remove_file(self.record_path());
            }
            Err(e) => self.fail(&e),
        }
    }

    pub fn status(&self) -> Value {
        let observed = self.observed();
        let session = self.session.lock().unwrap();
        let session = session.as_ref().map(|s| {
            // Chaque écran à son mode courant (un jeu a pu le changer), à sa place.
            let screens: Vec<Screen> = s
                .slots
                .iter()
                .enumerate()
                .map(|(i, slot)| {
                    let now = observed.as_ref().and_then(|o| o.slot(i)).map(|(m, _)| m).filter(|m| m.width > 0);
                    slot.placed.at(now.unwrap_or(slot.target()), slot.placed.x, slot.placed.y)
                })
                .collect();
            json!({
                "origin": s.origin,
                "mode": s.mode(),
                "screens": screens,
                "screens_requested": s.layout.len(),
                "user": s.user,
                "started_at": s.started_at,
                "seconds_left": s.until.map(|u| u.saturating_duration_since(Instant::now()).as_secs()),
                "applied": s.applied,
                "mode_policy": s.effective_policy(self.settings.lock().unwrap().on_mode_change),
                // HDR en place pour chaque écran, dans l'ordre de la demande,
                // et sa vérification (`null` : écran en SDR, ou pas vérifié).
                "hdr": s.started().hdr,
                "hdr_check": s.hdr_checks(),
            })
        });
        let driver = match self.backend.driver() {
            Ok(v) => json!({ "available": true, "info": v }),
            Err(e) => json!({ "available": false, "error": format!("{e:#}") }),
        };
        json!({
            "supported": !self.backend.simulated() && self.backend.supported(),
            "settings": *self.settings.lock().unwrap(),
            "driver": driver,
            "session": session,
            // Mode courant de l'écran virtuel principal et nombre d'écrans actifs, en session.
            "mode": observed.as_ref().map(|o| o.mode).filter(|m| m.width > 0),
            "displays": observed.as_ref().map(|o| o.displays),
            "last_error": *self.last_error.lock().unwrap(),
        })
    }

    /// Ce que la veille a vu en dernier, pendant une session.
    pub fn observed(&self) -> Option<Observed> {
        self.session.lock().unwrap().as_ref().and_then(|s| s.observed.clone())
    }

    /// Des écrans du Mac sont restés allumés à côté de l'écran virtuel.
    pub fn displays_on(&self) -> bool {
        self.session.lock().unwrap().as_ref().is_some_and(|s| s.to_switch_off || !s.applied["kept_on"].is_null())
    }

    /// L'appareil de la session dit s'il a montré une image ; `None` : il n'en
    /// dit rien (app cachée, ou d'avant 0.90), le décompte repart de zéro.
    pub fn picture(&self, device: &str, seen: Option<bool>, now: Instant) {
        if let Some(s) = self.session.lock().unwrap().as_mut().filter(|s| s.device.as_deref() == Some(device)) {
            match seen {
                Some(true) => (s.picture, s.picture_from) = (Some(true), None),
                Some(false) => s.picture = s.picture.or(Some(false)),
                None => {
                    s.picture = s.picture.filter(|seen| *seen);
                    s.picture_from = s.picture_from.map(|_| now);
                }
            }
        }
    }

    /// Station Mac : finit l'extinction que l'ouverture n'a pas pu attendre, un
    /// écran par tour ; et rend les écrans si l'appareil n'a reçu aucune image.
    fn follow_displays(&self, now: Instant) {
        let (dark, pending) = {
            let mut guard = self.session.lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            let dark = s.picture == Some(false) && s.picture_from.is_some_and(|t| now.saturating_duration_since(t) >= PICTURE_WITHIN);
            if dark {
                s.picture_from = None;
            }
            (dark, s.to_switch_off)
        };
        if dark {
            match self.backend.light() {
                Ok(false) => {}
                Ok(true) => {
                    if let Some(s) = self.session.lock().unwrap().as_mut() {
                        (s.to_switch_off, s.reisolate_gave_up) = (false, true);
                    }
                    self.event("warn", Msg::new("events.displaysNoPicture"));
                }
                Err(e) => tracing::warn!("retour des écrans du Mac : {e:#}"),
            }
            return;
        }
        if !pending {
            return;
        }
        let step = self.backend.switch_off();
        if matches!(step, Ok(SwitchOff::Waiting)) {
            return;
        }
        let kept = !matches!(step, Ok(SwitchOff::Done));
        if let Some(s) = self.session.lock().unwrap().as_mut() {
            s.to_switch_off = false;
            s.reisolate_gave_up |= kept;
        }
        match step {
            Ok(SwitchOff::KeptOn(why)) => tracing::warn!("écrans du Mac laissés allumés : {why}"),
            Err(e) => tracing::warn!("écrans du Mac laissés allumés : {e:#}"),
            _ => return tracing::info!("écrans du Mac éteints"),
        }
        self.event("warn", Msg::new("events.displaysKeptOn"));
    }

    /// Un tour de veille (chaque seconde pendant une session) : relit le mode
    /// des écrans virtuels et les écrans actifs, annonce un changement de
    /// mode, et éteint de nouveau un écran physique rallumé depuis 2 s.
    pub fn watch_tick(&self, now: Instant) {
        // Une création ou une fin en cours a la priorité : on repassera.
        let Ok(_op) = self.ops.try_lock() else { return };
        if self.session.lock().unwrap().is_none() {
            return;
        }
        let observed = self.backend.observe();
        self.follow_displays(now);
        let mut notes: Vec<(&str, Msg)> = Vec::new();
        let mut reisolate: Option<(Vec<(Created, Screen)>, u32)> = None;
        let mut fixes: Vec<Fix> = Vec::new();
        let default_policy = self.settings.lock().unwrap().on_mode_change;
        {
            let mut guard = self.session.lock().unwrap();
            let Some(s) = guard.as_mut() else { return };
            let policy = s.effective_policy(default_policy);
            s.observed = observed.clone();
            let Some(o) = observed else {
                // Veille muette : la stabilité d'un écran rallumé se recompte à son retour.
                s.others_since = None;
                return;
            };

            if s.resized_at.is_some_and(|t| now.saturating_duration_since(t) < RESIZE_GRACE) {
                return;
            }

            // Écran physique rallumé pendant la session.
            if o.others > 0 && !s.reisolate_gave_up && !s.keep_others && !s.to_switch_off {
                let since = *s.others_since.get_or_insert(now);
                // 10 s entre deux isolements, doublés après chaque échec (20, puis 40 s).
                let cooldown = REISOLATE_COOLDOWN * (1 << s.reisolate_failures.min(4));
                let cooled = s.last_reisolate.is_none_or(|t| now.duration_since(t) >= cooldown);
                if now.duration_since(since) >= PHYSICAL_DEBOUNCE && cooled {
                    s.reisolations.retain(|t| now.duration_since(*t) < REISOLATE_WINDOW);
                    if s.reisolations.len() >= MAX_REISOLATIONS {
                        s.reisolate_gave_up = true;
                        notes.push(("warn", Msg::new("events.displayKeepsTurningOn")));
                    } else if let [slot] = s.slots.as_slice() {
                        // En `follow`, le mode en cours est gardé (un jeu a pu le choisir).
                        let keep = if policy == ModePolicy::Follow && o.mode.width > 0 { o.mode } else { slot.target() };
                        reisolate = Some((vec![(slot.created, slot.placed.at(keep, 0, 0))], o.others));
                    } else {
                        // Plusieurs écrans : chacun reprend son mode et sa place
                        // du début de session (un mode gardé pourrait faire
                        // chevaucher un voisin).
                        reisolate = Some((s.slots.iter().map(|sl| (sl.created, sl.placed)).collect(), o.others));
                    }
                }
            } else {
                s.others_since = None;
            }

            // Mode changé sur l'ordinateur (jeu, réglage de Windows), écran par écran.
            let mut changed: Vec<Fix> = Vec::new();
            for (i, slot) in s.slots.iter_mut().enumerate() {
                let Some((mode, gdi_name)) = o.slot(i) else { continue };
                let target = slot.target();
                if mode.width > 0 && !same_mode(mode, target) {
                    if reisolate.is_some() {
                        continue;
                    }
                    if slot.announced != Some(mode) {
                        slot.announced = Some(mode);
                        let key = match policy {
                            ModePolicy::Follow => "events.displayModeFollowed",
                            ModePolicy::Restore => "events.displayModeRestored",
                        };
                        notes.push(("info", Msg::new(key).with("mode", mode_param(mode)).with("target", mode_param(target))));
                    }
                    changed.push(Fix { slot: i, gdi_name: gdi_name.to_string(), from: mode, target });
                } else if same_mode(mode, target) {
                    slot.announced = None;
                }
            }
            let due = s.last_mode_fix.is_none_or(|t| now.duration_since(t) >= MODE_FIX_INTERVAL);
            if policy == ModePolicy::Restore && due && !changed.is_empty() {
                s.mode_fixes.retain(|t| now.duration_since(*t) < MODE_FIX_WINDOW);
                if s.mode_fixes.len() >= MAX_MODE_FIXES {
                    // Le jeu remet sa définition après chaque remise : on
                    // arrête la ronde (et les relances d'image qu'elle coûte).
                    s.restore_gave_up = true;
                    notes.push(("warn", Msg::new("events.displayModeGaveUp").with("mode", mode_param(changed[0].from))));
                } else {
                    s.mode_fixes.push(now);
                    fixes = changed;
                }
            }
        }
        for (kind, msg) in notes {
            self.event(kind, msg);
        }
        for fix in fixes {
            self.fix_mode(fix, now);
        }
        if let Some((asked, others)) = reisolate {
            tracing::info!(
                "{others} écran(s) physique(s) rallumé(s) : nouvel isolement des écrans virtuels ({})",
                asked.iter().map(|(_, s)| format!("{} en ({}, {})", label(s.mode()), s.x, s.y)).collect::<Vec<_>>().join(", ")
            );
            match self.backend.isolate(&asked) {
                Ok(mut applied) => {
                    log_notes(&mut applied);
                    let kept_on = !applied["kept_on"].is_null();
                    let pending = applied["to_switch_off"].as_u64().unwrap_or(0) > 0;
                    if let Some(s) = self.session.lock().unwrap().as_mut() {
                        s.to_switch_off = pending;
                        s.reisolate_gave_up |= kept_on;
                        s.applied = applied;
                        s.last_reisolate = Some(now);
                        s.others_since = None;
                        s.reisolations.push(now);
                        s.reisolate_failures = 0;
                    }
                    // « Éteint de nouveau » seulement si c'est vrai.
                    if kept_on {
                        return self.event("warn", Msg::new("events.displaysKeptOn"));
                    }
                    if pending {
                        return;
                    }
                    self.event("info", if others > 1 {
                        Msg::new("events.displaysOffAgain").with("count", others)
                    } else {
                        Msg::new("events.displayOffAgain")
                    });
                }
                Err(e) => {
                    self.fail(&e);
                    let (first, gave_up) = match self.session.lock().unwrap().as_mut() {
                        Some(s) => {
                            s.last_reisolate = Some(now);
                            s.reisolate_failures += 1;
                            s.reisolate_gave_up = s.reisolate_failures >= MAX_REISOLATE_FAILURES;
                            (s.reisolate_failures == 1, s.reisolate_gave_up)
                        }
                        None => (false, false),
                    };
                    // Annoncé au premier échec et quand la console renonce, pas à chaque essai.
                    if first {
                        self.event("warn", Msg::new("events.displayOffFailed").with("error", crate::i18n::error_param(&e)));
                    } else if gave_up {
                        self.event("warn", Msg::new("events.displayOffGaveUp"));
                    }
                }
            }
        }
    }


    /// Fils dédiés : signaux de vie du pilote, puis surveillance des sessions.
    pub fn supervise(self: Arc<Self>) {
        // Signaux de vie : un fil à part, que rien d'autre ne retarde (NVML,
        // arrêt d'une session…), pour que le chien de garde (3 s) ne se déclenche
        // pas en pleine session.
        let pinger = self.clone();
        std::thread::spawn(move || {
            let mut ping_failed = false;
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if !pinger.alive.load(Ordering::SeqCst) {
                    ping_failed = false;
                    continue;
                }
                match pinger.backend.ping() {
                    Ok(()) => ping_failed = false,
                    Err(e) if !ping_failed => {
                        ping_failed = true;
                        pinger.fail(&e);
                    }
                    Err(_) => {}
                }
            }
        });

        // Taille du pointeur restée à rendre : un fil à part, l'agent pouvant
        // prendre jusqu'à 15 s.
        let pointer = self.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(10));
            pointer.retry_pointer();
        });

        std::thread::spawn(move || {
            let mut idle_since: Option<Instant> = None;
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let encoding = crate::gpu::encoding();
                let (active, expired_test, client_gone, origin) = {
                    let s = self.session.lock().unwrap();
                    match s.as_ref() {
                        Some(s) => (
                            true,
                            s.until.is_some_and(|u| Instant::now() > u),
                            s.last_seen.elapsed() > crate::activity::HEARTBEAT_GRACE,
                            Some(s.origin),
                        ),
                        None => (false, false, false, None),
                    }
                };

                if active {
                    self.watch_tick(Instant::now());
                    idle_since = if encoding { None } else { idle_since.or(Some(Instant::now())) };
                    let idle_long = idle_since.is_some_and(|t| t.elapsed() > Duration::from_secs(10));
                    if expired_test {
                        self.stop("fin du test");
                    } else if origin == Some(Origin::App) && client_gone && !encoding {
                        self.stop("l'appareil ne donne plus de nouvelles");
                    } else if origin == Some(Origin::Auto) && idle_long {
                        self.stop("plus aucun flux en cours");
                    }
                    continue;
                }

                idle_since = None;
                let settings = self.settings.lock().unwrap().clone();
                // Partage depuis le PC : l'image est celle d'un écran de
                // l'utilisateur, qui continue de s'en servir.
                if settings.trigger == Trigger::All && encoding && self.extra().is_none() && !self.sharing.load(Ordering::SeqCst) {
                    // Une opération en cours (l'écran d'une app en train d'être
                    // créé) a la priorité : on ne lui passe pas devant.
                    let Ok(_op) = self.ops.try_lock() else { continue };
                    if self.session.lock().unwrap().is_some() {
                        continue;
                    }
                    let mode = Mode { width: settings.width, height: settings.height, refresh: settings.refresh };
                    let _ = self.start_locked(Origin::Auto, vec![Screen::single(mode)], &[], None, None, None, None);
                }
            }
        });
    }

    /// Arrêt du service : l'ordinateur retrouve ses écrans tout de suite,
    /// sans attendre le prochain démarrage.
    pub fn shutdown(&self) {
        self.stop("arrêt de la console");
        self.retract("arrêt de la console");
    }
}


/// Station Mac sans l'agent des écrans virtuels (`kybernow-display`,
/// docs/station-macos.md) : le pilote est absent, `prepare` prend l'écran du
/// Mac tel qu'il est, comme une Station Windows sans SudoVDA.
#[cfg(not(windows))]
struct Absent;

#[cfg(not(windows))]
fn absent<T>() -> Result<T> {
    Err(crate::i18n::Msg::new("display.noVirtualDisplayAgent").into())
}

#[cfg(not(windows))]
impl Backend for Absent {
    fn driver(&self) -> Result<Value> {
        absent()
    }
    fn windows_workarounds(&self) -> bool {
        false
    }
    fn supported(&self) -> bool {
        false
    }
    fn process_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn console_user(&self) -> Option<String> {
        None
    }
    fn read_pointer(&self) -> Result<(String, PointerRecord)> {
        absent()
    }
    fn enlarge_pointer(&self, _: u32, _: u32) -> Result<Value> {
        absent()
    }
    fn restore_pointer(&self, _: &str, _: PointerRecord) -> Result<Value> {
        absent()
    }
    fn start_wgc(&self, screens: &[(String, u32)]) -> Vec<(String, Result<Value>)> {
        screens.iter().map(|(g, _)| (g.clone(), absent())).collect()
    }
    fn stop_wgc(&self) {}
    fn create(&self, _: [u8; 16], _: usize, _: Mode) -> Result<Created> {
        absent()
    }
    fn remove(&self, _: [u8; 16]) -> Result<()> {
        Ok(())
    }
    fn ping(&self) -> Result<()> {
        Ok(())
    }
    fn isolate(&self, _: &[(Created, Screen)]) -> Result<Value> {
        absent()
    }
    fn restore(&self) -> Result<()> {
        Ok(())
    }
    fn watch(&self, _: &[Created]) {}
    fn unwatch(&self) {}
    fn observe(&self) -> Option<Observed> {
        None
    }
    fn set_mode(&self, _: &str, _: Mode) -> Result<Mode> {
        absent()
    }
    fn displays(&self) -> Result<Vec<PhysicalDisplay>> {
        Ok(Vec::new())
    }
    fn set_hdr(&self, _: &[hdr::HdrAsk]) -> Result<Vec<hdr::HdrSeen>> {
        absent()
    }
    fn display_hdr(&self) -> Result<hdr::HdrSeen> {
        // Lu, sans HDR : la session prend l'écran du Mac en SDR (pour l'instant).
        Ok(hdr::HdrSeen { read: true, ..Default::default() })
    }
    fn hdr_user(&self, _: &hdr::UserRequest) -> Result<Vec<hdr::UserSeen>> {
        absent()
    }
}

/// Hors Windows : pilote simulé, pour développer l'interface sur Mac. La
/// veille y voit le mode demandé ; les tests changent les écrans à la main.
#[cfg(not(windows))]
#[derive(Clone, Default)]
struct Simulated {
    screen: Arc<Mutex<SimScreen>>,
}

#[cfg(not(windows))]
#[derive(Default)]
struct SimScreen {
    /// Mode de l'écran virtuel principal, s'il existe.
    mode: Option<Mode>,
    /// Mode des autres écrans virtuels (rangs 1 à 3), s'ils existent.
    extra: [Option<Mode>; MAX_SCREENS - 1],
    /// Écrans physiques allumés.
    others: u32,
    watching: bool,
    /// Écrans surveillés par la veille (rangs, le principal en premier).
    watched: Vec<u32>,
    isolations: u32,
    mode_fixes: u32,
    /// Les isolements échouent (écran virtuel introuvable, par exemple).
    isolate_fails: bool,
    isolate_attempts: u32,
    /// Rangs dont la création échoue, et ceux que Windows n'active pas.
    create_fails: Vec<usize>,
    inactive: Vec<u32>,
    /// Écrans (rang, place) donnés au dernier isolement.
    last_isolate: Vec<(u32, i32, i32)>,
    /// macOS ne répond pas : l'agent refuse les changements de taille.
    frozen: bool,
    /// Windows refuse les remises de mode (il garde le mode en place).
    refuse_modes: bool,
    /// Exécutables en marche.
    processes: Vec<String>,
    /// Rangs des écrans dans l'ordre de leur création.
    created: Vec<usize>,
    /// Écrans capturés par WGC.
    wgc: Vec<String>,
    /// Base du pointeur (`None` : valeur absente du profil) ; Windows refuse
    /// d'y toucher (pas de session ouverte).
    pointer_base: Option<u32>,
    pointer_fails: bool,
    /// Compte connecté à la console, s'il n'est pas celui par défaut.
    console_sid: Option<String>,
    /// Pings reçus, et écrans existants à chaque ping.
    pings: u32,
    /// HDR des écrans virtuels existants, par rang, et celui que Windows
    /// garde pour chaque écran d'une fois sur l'autre.
    hdr: [bool; MAX_SCREENS],
    hdr_memory: [bool; MAX_SCREENS],
    /// Rangs dont l'écran ne propose pas le HDR ; Windows ne confirme
    /// aucune bascule ; l'agent ne répond pas.
    hdr_unsupported: Vec<usize>,
    hdr_unconfirmed: bool,
    hdr_fails: bool,
    /// Appels à l'agent HDR, et écrans changés à chaque appel.
    hdr_calls: Vec<Vec<(usize, bool)>>,
    /// HDR de l'écran principal du PC.
    physical_hdr: bool,
    /// Ordre des bascules HDR (`hdr`) et des lancements WGC (`wgc`).
    steps: Vec<&'static str>,
    /// Profil par défaut et blanc du bureau de chaque écran (gardés par
    /// Windows d'une fois sur l'autre ; blanc absent : 240 nits), profils
    /// installés, et Windows qui refuse les profils.
    profiles: [Option<String>; MAX_SCREENS],
    whites: [Option<f32>; MAX_SCREENS],
    installed: Vec<String>,
    color_fails: bool,
    /// `GetDesc1` ne suit pas le profil (garde 1000 / 600 nits) ; ou
    /// seulement après cette voie (`None` : dès l'association pour tout l'ordinateur).
    desc_ignores_profile: bool,
    desc_needs: Option<hdr::Way>,
    /// Luminosité maximale de notre profil posé, par rang ; HDR coupé et remis depuis.
    profile_max: [Option<f32>; MAX_SCREENS],
    toggled: [bool; MAX_SCREENS],
    /// Portée du compte de l'utilisateur : profil par défaut par rang, nos
    /// profils associés ; l'agent de l'utilisateur ne répond pas, ou ne retire rien.
    user_profiles: [Option<String>; MAX_SCREENS],
    user_assoc: Vec<String>,
    user_fails: bool,
    user_restore_fails: bool,
    /// L'écran en plus : celui en place, combien de fois retiré, refus, et
    /// un système qui n'en veut pas pendant une session.
    added: Option<extra::Ask>,
    retracted: u32,
    extend_fails: bool,
    extend_alone: bool,
    /// L'écran suit la fenêtre de l'app.
    follow: Option<Follow>,
    /// Station Mac agitée : les écrans s'éteignent après l'ouverture, un par
    /// demande ; `keeps_on` : ils restent allumés par prudence.
    later: bool,
    keeps_on: bool,
    switch_offs: u32,
    lights: u32,
    /// Comme SudoVDA : ses modes sont ceux de sa création.
    fixed_modes: bool,
    /// Attente demandée (`wait_ms`) à chaque pose de profil, et à chaque appel de l'agent de l'utilisateur.
    waits: Vec<Option<u64>>,
    user_waits: Vec<u64>,
}

#[cfg(not(windows))]
impl SimScreen {
    /// Ce que `GetDesc1` rend pour l'écran `slot`.
    fn desc(&self, slot: usize) -> hdr::Luminance {
        let follows = match self.desc_needs {
            None | Some(hdr::Way::System) => true,
            Some(hdr::Way::User) => self.profiles[slot].as_ref().is_some_and(|p| self.user_assoc.contains(p)),
            Some(hdr::Way::Toggle) => self.toggled[slot],
        };
        match self.profile_max[slot].filter(|_| follows && !self.desc_ignores_profile) {
            Some(max) => hdr::Luminance { min: 0.0, max, max_full_frame: max },
            None => hdr::Luminance { min: 0.01, max: 1000.0, max_full_frame: 600.0 },
        }
    }
}

#[cfg(not(windows))]
impl SimScreen {
    fn slot_mut(&mut self, slot: usize) -> &mut Option<Mode> {
        if slot == 0 { &mut self.mode } else { &mut self.extra[slot - 1] }
    }
    fn exists(&self) -> usize {
        usize::from(self.mode.is_some()) + self.extra.iter().flatten().count()
    }
}

/// Compte simulé connecté à la console.
#[cfg(not(windows))]
const SIM_SID: &str = "S-1-5-21-0-0-0-1001";

#[cfg(not(windows))]
fn sim_gdi_name(slot: u32) -> String {
    format!("\\\\.\\DISPLAY{}", 9 + slot)
}

#[cfg(not(windows))]
impl Backend for Simulated {
    fn simulated(&self) -> bool {
        true
    }
    fn extends(&self) -> extra::Extends {
        if self.screen.lock().unwrap().extend_alone { extra::Extends::Alone } else { extra::Extends::Always }
    }
    fn extend(&self, ask: &extra::Ask) -> Result<extra::Extra> {
        let mut screen = self.screen.lock().unwrap();
        if screen.extend_fails {
            bail!("écran en plus refusé (simulation)");
        }
        screen.added = Some(ask.clone());
        Ok(extra::Extra { gdi_name: "\\\\.\\DISPLAY20".into(), mode: ask.mode })
    }
    fn retract(&self) -> Result<()> {
        let mut screen = self.screen.lock().unwrap();
        screen.retracted += u32::from(screen.added.take().is_some());
        Ok(())
    }
    fn driver(&self) -> Result<Value> {
        Ok(json!({ "version": "simulation", "watchdog_seconds": 3 }))
    }
    fn process_names(&self) -> Vec<String> {
        self.screen.lock().unwrap().processes.clone()
    }
    fn start_wgc(&self, screens: &[(String, u32)]) -> Vec<(String, Result<Value>)> {
        let mut screen = self.screen.lock().unwrap();
        screen.wgc = screens.iter().map(|(g, _)| g.clone()).collect();
        screen.steps.push("wgc");
        screens
            .iter()
            .map(|(g, _)| (g.clone(), Ok(json!({ "width": 1920, "height": 1080, "cursor_excluded": true, "border_required": false, "first_frame": true }))))
            .collect()
    }
    fn stop_wgc(&self) {
        self.screen.lock().unwrap().wgc.clear();
    }
    fn console_user(&self) -> Option<String> {
        let screen = self.screen.lock().unwrap();
        (!screen.pointer_fails).then(|| screen.console_sid.clone().unwrap_or_else(|| SIM_SID.to_string()))
    }
    fn read_pointer(&self) -> Result<(String, PointerRecord)> {
        let screen = self.screen.lock().unwrap();
        if screen.pointer_fails {
            bail!("(simulé) aucune session Windows ouverte");
        }
        let sid = screen.console_sid.clone().unwrap_or_else(|| SIM_SID.to_string());
        Ok((sid, PointerRecord { previous_base: screen.pointer_base, previous_size: None }))
    }
    fn enlarge_pointer(&self, step: u32, base: u32) -> Result<Value> {
        let mut screen = self.screen.lock().unwrap();
        if screen.pointer_fails {
            bail!("(simulé) aucune session Windows ouverte");
        }
        let previous = screen.pointer_base;
        if previous.unwrap_or(32) >= base {
            return Ok(json!({ "changed": false, "base": previous.unwrap_or(32) }));
        }
        screen.pointer_base = Some(base);
        let shown = |logical: u32| json!({ "px": logical * 3 / 2, "scale": 150, "logical": logical });
        Ok(json!({ "changed": true, "base": base, "step": step, "method": "simulé", "previous_base": previous, "previous_size": null, "registry_base": base, "shown_before": shown(previous.unwrap_or(32)), "shown_after": shown(base) }))
    }
    fn restore_pointer(&self, sid: &str, record: PointerRecord) -> Result<Value> {
        let mut screen = self.screen.lock().unwrap();
        if screen.pointer_fails {
            bail!("(simulé) aucune session Windows ouverte");
        }
        if sid != screen.console_sid.as_deref().unwrap_or(SIM_SID) {
            bail!("(simulé) autre compte");
        }
        screen.pointer_base = record.previous_base;
        let base = record.previous_base.unwrap_or(32);
        Ok(json!({ "base": base, "method": "simulé", "registry_base": record.previous_base, "shown_after": { "px": base * 3 / 2, "scale": 150, "logical": base } }))
    }
    fn create(&self, _: [u8; 16], slot: usize, mode: Mode) -> Result<Created> {
        let mut screen = self.screen.lock().unwrap();
        if screen.create_fails.contains(&slot) {
            bail!("(simulé) le pilote refuse l'écran {}", slot + 1);
        }
        tracing::info!("(simulé) création d'un écran {}×{} à {} Hz", mode.width, mode.height, mode.refresh);
        *screen.slot_mut(slot) = Some(mode);
        screen.created.push(slot);
        screen.hdr[slot] = screen.hdr_memory[slot];
        Ok(Created { luid_low: 0, luid_high: 0, target: slot as u32 })
    }
    fn remove(&self, guid: [u8; 16]) -> Result<()> {
        let slot = (0..MAX_SCREENS).find(|i| slot_guid(*i) == guid).unwrap_or(0);
        let mut screen = self.screen.lock().unwrap();
        *screen.slot_mut(slot) = None;
        screen.hdr[slot] = false;
        Ok(())
    }
    fn light(&self) -> Result<bool> {
        let mut screen = self.screen.lock().unwrap();
        screen.lights += 1;
        screen.others = 2;
        Ok(true)
    }
    fn switch_off(&self) -> Result<SwitchOff> {
        let mut screen = self.screen.lock().unwrap();
        screen.switch_offs += 1;
        screen.others = screen.others.saturating_sub(1);
        Ok(if screen.others == 0 { SwitchOff::Done } else { SwitchOff::Waiting })
    }
    fn ping(&self) -> Result<()> {
        self.screen.lock().unwrap().pings += 1;
        Ok(())
    }
    fn isolate(&self, screens: &[(Created, Screen)]) -> Result<Value> {
        let mut screen = self.screen.lock().unwrap();
        screen.isolate_attempts += 1;
        if screen.isolate_fails {
            bail!("(simulé) l'écran virtuel n'apparaît pas dans la configuration d'affichage");
        }
        let disabled = if screen.later || screen.keeps_on { 0 } else { std::mem::take(&mut screen.others) };
        screen.isolations += 1;
        screen.last_isolate = screens.iter().map(|(c, s)| (c.target, s.x, s.y)).collect();
        let mut list = Vec::new();
        for (c, s) in screens {
            if screen.inactive.contains(&c.target) {
                list.push(Value::Null);
                continue;
            }
            *screen.slot_mut(c.target as usize) = Some(s.mode());
            list.push(json!({ "gdi_name": sim_gdi_name(c.target), "width": s.width, "height": s.height, "refresh": s.refresh, "x": s.x, "y": s.y }));
        }
        let (_, primary) = screens[0];
        let mut applied = json!({ "gdi_name": sim_gdi_name(0), "width": primary.width, "height": primary.height, "refresh": primary.refresh, "disabled_others": disabled });
        if screen.keeps_on {
            applied["kept_on"] = json!("unconfirmed");
        } else if screen.later {
            applied["to_switch_off"] = json!(screen.others);
        }
        if screens.len() > 1 {
            applied["screens"] = Value::Array(list);
            applied["scales"] = json!(vec![150; screens.len()]);
        }
        Ok(applied)
    }
    fn restore(&self) -> Result<()> {
        tracing::info!("(simulé) restauration des écrans");
        Ok(())
    }
    fn watch(&self, created: &[Created]) {
        let mut screen = self.screen.lock().unwrap();
        screen.watching = true;
        screen.watched = created.iter().map(|c| c.target).collect();
    }
    fn unwatch(&self) {
        let mut screen = self.screen.lock().unwrap();
        screen.watching = false;
        screen.watched.clear();
    }
    fn set_mode(&self, gdi_name: &str, mode: Mode) -> Result<Mode> {
        let mut screen = self.screen.lock().unwrap();
        let slot = (0..MAX_SCREENS as u32).find(|i| sim_gdi_name(*i) == gdi_name).unwrap_or(0);
        screen.mode_fixes += 1;
        if screen.frozen {
            bail!(Msg::new("api.displaysStuck"));
        }
        if screen.refuse_modes {
            return Ok(screen.slot_mut(slot as usize).unwrap_or(Mode { width: 0, height: 0, refresh: 0 }));
        }
        *screen.slot_mut(slot as usize) = Some(mode);
        Ok(mode)
    }
    fn reserve(&self, follow: Option<Follow>) {
        self.screen.lock().unwrap().follow = follow;
    }
    fn resizes(&self) -> bool {
        let screen = self.screen.lock().unwrap();
        screen.follow.is_some() && !screen.fixed_modes
    }
    fn has_room(&self, width: u32, height: u32) -> bool {
        self.screen.lock().unwrap().follow.is_none_or(|f| f.holds(width, height))
    }
    fn known_sizes(&self, built: Mode) -> Vec<(u32, u32)> {
        if self.screen.lock().unwrap().fixed_modes { sudovda_sizes(built) } else { Vec::new() }
    }
    fn observe(&self) -> Option<Observed> {
        let mut screen = self.screen.lock().unwrap();
        let mode = screen.mode.filter(|_| screen.watching)?;
        let watched = screen.watched.clone();
        let extra = watched
            .iter()
            .skip(1)
            .map(|slot| (screen.slot_mut(*slot as usize).unwrap_or(Mode { width: 0, height: 0, refresh: 0 }), sim_gdi_name(*slot)))
            .collect();
        let virtuals = screen.exists() as u32;
        Some(Observed { mode, gdi_name: sim_gdi_name(0), displays: virtuals + screen.others, others: screen.others, extra })
    }
    fn displays(&self) -> Result<Vec<PhysicalDisplay>> {
        // Deux écrans, le second à gauche du principal (l'ordre du partage les remet).
        let d = |n: u32, x: i32, width: u32, height: u32, refresh: u32| PhysicalDisplay {
            name: format!("\\\\.\\DISPLAY{n}"),
            x,
            y: 0,
            width,
            height,
            refresh,
            primary: x == 0,
        };
        Ok(vec![d(2, -1920, 1920, 1080, 60), d(1, 0, 3840, 2160, 144)])
    }
    fn set_hdr(&self, asks: &[hdr::HdrAsk]) -> Result<Vec<hdr::HdrSeen>> {
        let mut screen = self.screen.lock().unwrap();
        screen.steps.push("hdr");
        if screen.hdr_fails {
            bail!("(simulé) l'agent d'affichage ne répond pas");
        }
        let mut changed = Vec::new();
        let mut seen = Vec::new();
        for ask in asks {
            let (c, want) = (&ask.created, &ask.on);
            let slot = c.target as usize;
            let mut s = hdr::HdrSeen { gdi_name: Some(sim_gdi_name(c.target)), ..hdr::HdrSeen::default() };
            if screen.slot_mut(slot).is_none() {
                s.error = Some("(simulé) écran introuvable".into());
                if ask.restore.is_some() {
                    s.color = Some(hdr::ColorSeen { error: Some("écran introuvable".into()), ..hdr::ColorSeen::default() });
                }
                seen.push(s);
                continue;
            }
            // Couleur d'avant remise d'abord.
            if let Some(r) = &ask.restore {
                screen.profile_max[slot] = None;
                screen.profiles[slot] = r.profile.clone();
                screen.whites[slot] = r.sdr_white;
                screen.installed.retain(|p| *p != r.installed);
                s.color = Some(hdr::ColorSeen { restored: true, white: Some(screen.whites[slot].unwrap_or(240.0)), ..hdr::ColorSeen::default() });
            }
            s.read = true;
            s.supported = !screen.hdr_unsupported.contains(&slot);
            s.before = screen.hdr[slot];
            // Voie `Toggle` : HDR coupé puis remis ; Windows relit le profil posé.
            if ask.toggle && *want && s.before {
                screen.toggled[slot] = screen.profile_max[slot].is_some();
                s.method = Some("simulé".into());
                s.waited_ms = Some(0);
            }
            if *want != s.before {
                if *want && !s.supported {
                    s.error = Some("l'écran ne propose pas le HDR".into());
                } else if screen.hdr_unconfirmed {
                    s.method = Some("simulé".into());
                    s.error = Some("Windows n'a pas confirmé en 2 s".into());
                } else {
                    screen.hdr[slot] = *want;
                    screen.hdr_memory[slot] = *want;
                    s.method = Some("simulé".into());
                    s.waited_ms = Some(0);
                    changed.push((slot, *want));
                }
            }
            s.active = screen.hdr[slot];
            s.sdr_white = Some(screen.whites[slot].unwrap_or(240.0));
            if let Some(apply) = ask.apply.as_ref().filter(|_| s.active) {
                screen.waits.push(ask.wait_ms);
                let mut color = hdr::ColorSeen {
                    original_profile: screen.profiles[slot].clone(),
                    original_white: Some(screen.whites[slot].unwrap_or(240.0)),
                    ..hdr::ColorSeen::default()
                };
                if let Some(old) = &apply.replace {
                    screen.installed.retain(|p| p != old);
                }
                if screen.color_fails {
                    color.error = Some("(simulé) Windows refuse le profil".into());
                } else {
                    assert!(apply.profile.exists(), "profil généré avant l'appel à l'agent");
                    let name = apply.profile.file_name().unwrap().to_string_lossy().into_owned();
                    screen.installed.push(name.clone());
                    screen.profiles[slot] = Some(name.clone());
                    screen.whites[slot] = Some(apply.sdr_white);
                    color.installed = Some(name.clone());
                    color.system_default = Some(name);
                    screen.profile_max[slot] = Some(apply.max);
                    screen.toggled[slot] = false;
                }
                color.white = Some(screen.whites[slot].unwrap_or(240.0));
                s.sdr_white = color.white;
                s.color = Some(color);
            }
            s.luminance = Some(screen.desc(slot));
            seen.push(s);
        }
        screen.hdr_calls.push(changed);
        Ok(seen)
    }
    fn hdr_user(&self, request: &hdr::UserRequest) -> Result<Vec<hdr::UserSeen>> {
        let mut screen = self.screen.lock().unwrap();
        screen.steps.push("user");
        if screen.user_fails {
            bail!("(simulé) aucun compte connecté à la session");
        }
        screen.user_waits.push(request.wait_ms);
        let mut seen = Vec::new();
        for ask in &request.screens {
            let slot = ask.created.target as usize;
            let mut u = hdr::UserSeen { scope: Some("user".into()), ..hdr::UserSeen::default() };
            if ask.restore {
                if screen.user_restore_fails {
                    u.error = Some("(simulé) portée du compte inaccessible".into());
                } else {
                    screen.user_assoc.retain(|p| *p != ask.profile);
                    screen.user_profiles[slot] = ask.original.clone();
                    u.restored = true;
                }
            } else {
                u.original = screen.user_profiles[slot].clone();
                screen.user_assoc.push(ask.profile.clone());
                screen.user_profiles[slot] = Some(ask.profile.clone());
                u.associated = true;
                u.luminance = Some(screen.desc(slot));
            }
            u.default_after = screen.user_profiles[slot].clone();
            seen.push(u);
        }
        Ok(seen)
    }
    fn display_hdr(&self) -> Result<hdr::HdrSeen> {
        let mut screen = self.screen.lock().unwrap();
        screen.steps.push("pc");
        Ok(hdr::HdrSeen { read: true, supported: true, before: screen.physical_hdr, active: screen.physical_hdr, gdi_name: Some("\\\\.\\DISPLAY1".into()), ..hdr::HdrSeen::default() })
    }
}

#[cfg(windows)]
mod windows {
    use super::*;

    pub struct WinBackend {
        data_dir: PathBuf,
        device: Mutex<Option<sudovda::Device>>,
        watch: watch::Watch,
        /// Captures WGC en cours (voir `WgcRun`).
        wgc: Mutex<Option<WgcRun>>,
        extra: Mutex<Option<beside::Run>>,
    }

    /// Captures WGC d'une session : le repère lu par txproto, et le fichier
    /// `run` du dossier de l'agent de l'utilisateur, rafraîchi chaque seconde
    /// par un fil à lui (ni la veille ni une opération longue ne le
    /// retardent). Les fichiers de ce dossier ne sont touchés qu'au nom de
    /// l'utilisateur.
    struct WgcRun {
        user: Arc<agent::ConsoleUser>,
        run_file: PathBuf,
        /// Vrai une fois la session finie : le fil ne réécrit plus `run`.
        stopped: Arc<Mutex<bool>>,
        _marker: SessionMarker,
    }

    /// Repère de session (`wgc_shared::SESSION_NAME`) : mémoire partagée de
    /// l'espace global, accès SYSTEM seul, retirée quand Admin la ferme.
    struct SessionMarker {
        mapping: windows_sys::Win32::Foundation::HANDLE,
        view: windows_sys::Win32::System::Memory::MEMORY_MAPPED_VIEW_ADDRESS,
    }

    // Handles du noyau, utilisables depuis n'importe quel fil.
    unsafe impl Send for SessionMarker {}
    unsafe impl Sync for SessionMarker {}

    impl SessionMarker {
        fn create(token: &str, ids: &[String]) -> Result<Self> {
            use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, LocalFree};
            use windows_sys::Win32::Security::Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            };
            use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
            use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, PAGE_READWRITE};
            let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
            let sddl = wide("D:P(A;;GA;;;SY)");
            let name = wide(wgc_shared::SESSION_NAME);
            unsafe {
                let mut descriptor: PSECURITY_DESCRIPTOR = std::ptr::null_mut();
                if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut descriptor, std::ptr::null_mut()) == 0 {
                    bail!("repère de session : {}", std::io::Error::last_os_error());
                }
                let attrs = SECURITY_ATTRIBUTES {
                    nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: descriptor,
                    bInheritHandle: 0,
                };
                let size = wgc_shared::SESSION_SIZE as u32;
                let mapping = CreateFileMappingW(INVALID_HANDLE_VALUE, &attrs, PAGE_READWRITE, 0, size, name.as_ptr());
                let error = std::io::Error::last_os_error();
                LocalFree(descriptor);
                if mapping.is_null() {
                    bail!("repère de session : {error}");
                }
                let view = MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, wgc_shared::SESSION_SIZE);
                if view.Value.is_null() {
                    let error = std::io::Error::last_os_error();
                    CloseHandle(mapping);
                    bail!("repère de session : {error}");
                }
                // Seul SYSTEM peut le créer dans l'espace global : un repère
                // resté d'une session précédente est réécrit.
                (view.Value as *mut wgc_shared::SessionHeader).write_volatile(wgc_shared::SessionHeader::new(token, ids));
                Ok(Self { mapping, view })
            }
        }
    }

    impl Drop for SessionMarker {
        fn drop(&mut self) {
            unsafe {
                windows_sys::Win32::System::Memory::UnmapViewOfFile(self.view);
                windows_sys::Win32::Foundation::CloseHandle(self.mapping);
            }
        }
    }

    /// Écrit `token` dans `run_file` sans jamais le laisser vide : fichier
    /// temporaire puis renommage, au nom de l'utilisateur.
    fn write_run(user: &agent::ConsoleUser, run_file: &std::path::Path, token: &str) -> Result<()> {
        user.act(|| {
            let tmp = run_file.with_file_name(format!("wgc-run.{:08x}.tmp", rand::random::<u32>()));
            std::fs::write(&tmp, token)?;
            std::fs::rename(&tmp, run_file).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp);
            })
        })?
        .map_err(Into::into)
    }

    impl WinBackend {
        pub fn new(data_dir: PathBuf) -> Self {
            let _ = beside::forget(&data_dir);
            Self { watch: watch::Watch::new(&data_dir), data_dir, device: Mutex::new(None), wgc: Mutex::new(None), extra: Mutex::new(None) }
        }

        fn with_device<T>(&self, f: impl FnOnce(&sudovda::Device) -> Result<T>) -> Result<T> {
            let mut guard = self.device.lock().unwrap();
            if guard.is_none() {
                *guard = Some(sudovda::Device::open()?);
            }
            let result = f(guard.as_ref().unwrap());
            if result.is_err() {
                // Le pilote a pu être rechargé : on rouvrira au prochain appel.
                *guard = None;
            }
            result
        }
    }

    impl Backend for WinBackend {
        fn driver(&self) -> Result<Value> {
            self.with_device(|d| {
                let (timeout, _) = d.watchdog().unwrap_or((0, 0));
                Ok(json!({ "version": d.protocol_version()?, "watchdog_seconds": timeout }))
            })
        }
        fn enlarge_pointer(&self, step: u32, base: u32) -> Result<Value> {
            let args = ["pointer-size".to_string(), "--step".into(), step.to_string(), "--base".into(), base.to_string()];
            agent::run_as_user(&args, 15_000)
        }
        fn console_user(&self) -> Option<String> {
            agent::ConsoleUser::open().and_then(|u| u.sid()).ok()
        }
        fn read_pointer(&self) -> Result<(String, PointerRecord)> {
            let v = agent::run_as_user(&["pointer-read".to_string()], 10_000)?;
            let sid = v["sid"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| anyhow::anyhow!("compte de l'agent inconnu"))?;
            let n = |k: &str| v[k].as_u64().map(|n| n as u32);
            Ok((sid.to_string(), PointerRecord { previous_base: n("previous_base"), previous_size: n("previous_size") }))
        }
        fn restore_pointer(&self, sid: &str, record: PointerRecord) -> Result<Value> {
            let mut args = vec!["pointer-restore".to_string(), "--sid".into(), sid.to_string()];
            if let Some(base) = record.previous_base {
                args.extend(["--base".to_string(), base.to_string()]);
            }
            if let Some(size) = record.previous_size {
                args.extend(["--size".to_string(), size.to_string()]);
            }
            agent::run_as_user(&args, 15_000)
        }
        fn start_wgc(&self, screens: &[(String, u32)]) -> Vec<(String, Result<Value>)> {
            self.stop_wgc();
            let all_failed = |e: &anyhow::Error| screens.iter().map(|(g, _)| (g.clone(), Err(anyhow::anyhow!("{e:#}")))).collect();
            // Personne n'est connecté à Windows : la duplication reste.
            let user = match agent::ConsoleUser::open() {
                Ok(user) => Arc::new(user),
                Err(e) => return all_failed(&e),
            };
            let dir = match user.agent_dir() {
                Ok(dir) => dir,
                Err(e) => return all_failed(&e),
            };
            let token = format!("{:016x}", rand::random::<u64>());
            // Repère d'abord : txproto ne cherche un agent que pour ces écrans.
            let ids: Vec<String> = screens.iter().map(|(g, _)| wgc_shared::screen_id(g)).collect();
            let marker = match SessionMarker::create(&token, &ids) {
                Ok(marker) => marker,
                Err(e) => return all_failed(&e),
            };
            let run_file = dir.join("wgc-run");
            if let Err(e) = write_run(&user, &run_file, &token) {
                return all_failed(&e);
            }
            let stopped = Arc::new(Mutex::new(false));
            {
                let (user, run_file, token, stopped) = (user.clone(), run_file.clone(), token.clone(), stopped.clone());
                std::thread::spawn(move || {
                    let mut warned = false;
                    loop {
                        std::thread::sleep(Duration::from_secs(1));
                        let stopped = stopped.lock().unwrap();
                        if *stopped {
                            break;
                        }
                        // Une fois par session : au-delà de 15 s sans rafraîchissement, les agents s'arrêtent.
                        if let Err(e) = write_run(&user, &run_file, &token) {
                            if !warned {
                                warned = true;
                                tracing::warn!("capture WGC : fichier run non rafraîchi au nom de l'utilisateur ({e:#})");
                            }
                        }
                    }
                });
            }
            *self.wgc.lock().unwrap() = Some(WgcRun { user: user.clone(), run_file: run_file.clone(), stopped, _marker: marker });
            let read_status = |path: &std::path::Path| -> Option<Value> {
                let text = user.act(|| std::fs::read_to_string(path)).ok()?.ok()?;
                serde_json::from_str::<Value>(&text).ok()
            };
            let mut results = Vec::new();
            let mut waiting = Vec::new();
            for (gdi_name, refresh) in screens {
                let status = dir.join(format!("wgc-{}.json", wgc_shared::screen_id(gdi_name)));
                let _ = user.act(|| std::fs::remove_file(&status));
                let args = [
                    "wgc-capture".to_string(),
                    "--gdi-name".into(), gdi_name.clone(),
                    "--run-file".into(), run_file.display().to_string(),
                    "--token".into(), token.clone(),
                    "--status".into(), status.display().to_string(),
                    "--refresh".into(), refresh.to_string(),
                ];
                match agent::spawn_as_user(&user, &args) {
                    Ok(()) => waiting.push((gdi_name.clone(), status)),
                    Err(e) => results.push((gdi_name.clone(), Err(e))),
                }
            }
            // Chaque agent dit « ready » dès que sa capture tourne.
            let deadline = std::time::Instant::now() + Duration::from_secs(5);
            while !waiting.is_empty() {
                waiting.retain(|(gdi_name, status)| {
                    let Some(v) = read_status(status) else { return true };
                    match v["state"].as_str() {
                        Some("ready") => results.push((gdi_name.clone(), Ok(v))),
                        Some("failed") => results.push((gdi_name.clone(), Err(anyhow::anyhow!("{}", v["error"].as_str().unwrap_or("échec"))))),
                        _ => return true,
                    }
                    false
                });
                if std::time::Instant::now() > deadline {
                    for (gdi_name, _) in waiting.drain(..) {
                        results.push((gdi_name, Err(anyhow::anyhow!("pas prête en 5 s"))));
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            // Première image de Windows : attendue 2 s au plus (journal seulement ;
            // l'agent refait la capture à 1 s sans image).
            let first_deadline = std::time::Instant::now() + Duration::from_secs(2);
            for (gdi_name, result) in results.iter_mut() {
                let Ok(v) = result else { continue };
                let status = dir.join(format!("wgc-{}.json", wgc_shared::screen_id(gdi_name)));
                while v["first_frame"].as_bool() != Some(true) && std::time::Instant::now() < first_deadline {
                    std::thread::sleep(Duration::from_millis(100));
                    if let Some(next) = read_status(&status) {
                        if next["state"] == "ready" {
                            *v = next;
                        }
                    }
                }
            }
            results
        }
        fn stop_wgc(&self) {
            let Some(run) = self.wgc.lock().unwrap().take() else { return };
            // Le fil ne réécrit plus `run` ; les agents s'arrêtent dès qu'ils
            // le voient absent (1,5 s). Le repère disparaît avec `run`.
            *run.stopped.lock().unwrap() = true;
            let _ = run.user.act(|| std::fs::remove_file(&run.run_file));
        }
        fn process_names(&self) -> Vec<String> {
            use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
            use windows_sys::Win32::System::Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
            };
            let mut names = Vec::new();
            unsafe {
                let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
                if snap == INVALID_HANDLE_VALUE {
                    return names;
                }
                let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..std::mem::zeroed() };
                let mut ok = Process32FirstW(snap, &mut entry) != 0;
                while ok {
                    let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                    names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
                    ok = Process32NextW(snap, &mut entry) != 0;
                }
                CloseHandle(snap);
            }
            names
        }
        fn create(&self, guid: [u8; 16], slot: usize, mode: Mode) -> Result<Created> {
            let c = self.with_device(|d| d.add(guid, slot, mode.width, mode.height, mode.refresh))?;
            Ok(Created { luid_low: c.adapter_luid_low, luid_high: c.adapter_luid_high, target: c.target_id })
        }
        fn remove(&self, guid: [u8; 16]) -> Result<()> {
            self.with_device(|d| d.remove(guid))
        }
        fn ping(&self) -> Result<()> {
            self.with_device(|d| d.ping())
        }
        fn isolate(&self, screens: &[(Created, Screen)]) -> Result<Value> {
            // Un écran : l'isolement de toujours.
            if let [(c, s)] = screens {
                let args = [
                    "isolate".to_string(),
                    "--luid-low".into(), c.luid_low.to_string(),
                    "--luid-high".into(), c.luid_high.to_string(),
                    "--target".into(), c.target.to_string(),
                    "--width".into(), s.width.to_string(),
                    "--height".into(), s.height.to_string(),
                    "--refresh".into(), s.refresh.to_string(),
                ];
                return agent::run(&self.data_dir, &args);
            }
            let mut args = vec!["isolate-many".to_string()];
            for (c, s) in screens {
                args.push("--screen".into());
                args.push(Placement { created: *c, mode: s.mode(), x: s.x, y: s.y }.to_arg());
            }
            agent::run(&self.data_dir, &args)
        }
        fn isolate_keeping_others(&self, screens: &[(Created, Screen)]) -> Result<Value> {
            let mut args = vec!["isolate-many".to_string(), "--keep-others".to_string()];
            for (c, s) in screens {
                args.push("--screen".into());
                args.push(Placement { created: *c, mode: s.mode(), x: s.x, y: s.y }.to_arg());
            }
            agent::run(&self.data_dir, &args)
        }
        fn restore(&self) -> Result<()> {
            agent::run(&self.data_dir, &["restore".to_string()]).map(|_| ())
        }
        fn watch(&self, created: &[Created]) {
            self.watch.start(&self.data_dir, created);
        }
        fn unwatch(&self) {
            self.watch.stop();
        }
        fn observe(&self) -> Option<Observed> {
            self.watch.observe(&self.data_dir)
        }
        /// Pas pendant une session : les écrans créés après le premier ont deux
        /// défauts connus (docs/multi-ecrans.md).
        fn extends(&self) -> extra::Extends {
            extra::Extends::Alone
        }
        fn extend(&self, ask: &extra::Ask) -> Result<extra::Extra> {
            self.retract()?;
            let (run, made) = beside::Run::start(&self.data_dir, ask)?;
            *self.extra.lock().unwrap() = Some(run);
            Ok(made)
        }
        fn retract(&self) -> Result<()> {
            let run = self.extra.lock().unwrap().take();
            run.map_or(Ok(()), beside::Run::leave)
        }
        fn known_sizes(&self, built: Mode) -> Vec<(u32, u32)> {
            super::sudovda_sizes(built)
        }
        fn set_mode(&self, gdi_name: &str, mode: Mode) -> Result<Mode> {
            if gdi_name.is_empty() {
                bail!("écran virtuel introuvable pour remettre son mode");
            }
            let args = [
                "set-mode".to_string(),
                "--gdi-name".into(), gdi_name.to_string(),
                "--width".into(), mode.width.to_string(),
                "--height".into(), mode.height.to_string(),
                "--refresh".into(), mode.refresh.to_string(),
            ];
            let v = agent::run_with_timeout(&self.data_dir, &args, 10_000)?;
            let n = |k: &str| v[k].as_u64().unwrap_or(0) as u32;
            Ok(Mode { width: n("width"), height: n("height"), refresh: n("refresh") })
        }
        fn displays(&self) -> Result<Vec<PhysicalDisplay>> {
            // Lu dans la session de l'écran : la session 0 du service n'en a pas.
            let v = agent::run_with_timeout(&self.data_dir, &["displays".to_string()], 10_000)?;
            Ok(serde_json::from_value(v["displays"].clone())?)
        }
        fn set_hdr(&self, asks: &[hdr::HdrAsk]) -> Result<Vec<hdr::HdrSeen>> {
            // La demande passe par un fichier du dossier des données (SYSTEM et administrateurs).
            let dir = self.data_dir.join("display");
            std::fs::create_dir_all(&dir)?;
            let request = dir.join(format!("hdr-request-{}.json", rand::random::<u32>()));
            std::fs::write(&request, serde_json::to_vec(&hdr::HdrRequest { screens: asks.to_vec() })?)?;
            let args = ["hdr".to_string(), "--request".into(), request.display().to_string()];
            // L'agent attend Windows 2 s au plus, DXGI 1 s ; son lancement en plus.
            let v = agent::run_with_timeout(&self.data_dir, &args, 15_000);
            let _ = std::fs::remove_file(&request);
            let seen: Vec<hdr::HdrSeen> = serde_json::from_value(v?["screens"].clone())?;
            if seen.len() != asks.len() {
                bail!("l'agent HDR a répondu pour {} écran(s) sur {}", seen.len(), asks.len());
            }
            Ok(seen)
        }
        fn display_hdr(&self) -> Result<hdr::HdrSeen> {
            let v = agent::run_with_timeout(&self.data_dir, &["hdr-primary".to_string()], 10_000)?;
            Ok(serde_json::from_value(v)?)
        }
        fn hdr_user(&self, request: &hdr::UserRequest) -> Result<Vec<hdr::UserSeen>> {
            // Demande en hexadécimal sur la ligne de commande : l'agent de
            // l'utilisateur ne peut pas lire le dossier des données d'Admin.
            let args = ["hdr-user".to_string(), "--request-hex".into(), hex::encode(serde_json::to_vec(request)?)];
            let v = agent::run_as_user(&args, 10_000 + request.wait_ms as u32)?;
            let seen: Vec<hdr::UserSeen> = serde_json::from_value(v["screens"].clone())?;
            if seen.len() != request.screens.len() {
                bail!("l'agent de l'utilisateur a répondu pour {} écran(s) sur {}", seen.len(), request.screens.len());
            }
            Ok(seen)
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn identifiant_de_kyber_comme_txproto() {
        // La valeur de l'exemple du contrat (docs/kybernow-share.md) : `\\.\DISPLAY5`.
        assert_eq!(kyber_display_id("\\\\.\\DISPLAY5"), 2221634456);
        assert_eq!(kyber_display_id("\\\\.\\DISPLAY1"), 1478326155);
        // Station Mac : relevés dans le journal de Kyber (XG32UQ, écran 4 ; Studio Display, écran 3).
        assert_eq!(kyber_display_id("mac:4"), 90593968);
        assert_eq!(kyber_display_id("mac:3"), 3295542838);
    }

    #[test]
    fn ecrans_du_partage_principal_d_abord() {
        let d = |n: u32, x: i32, y: i32, primary: bool| PhysicalDisplay { name: format!("D{n}"), x, y, width: 1920, height: 1080, refresh: 60, primary };
        let ordered = order_displays(vec![d(3, 1920, 0, false), d(2, -1920, 0, false), d(1, 0, 0, true), d(4, 0, 1080, false)]);
        assert_eq!(ordered.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["D1", "D2", "D4", "D3"]);
    }

    fn manager() -> Arc<Manager> {
        let dir = std::env::temp_dir().join(format!("kn-display-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        Manager::new(dir, VdSettings::default())
    }

    const MAC: Mode = Mode { width: 3456, height: 2234, refresh: 120 };
    const TV: Mode = Mode { width: 3840, height: 2160, refresh: 60 };
    const GAME: Mode = Mode { width: 1920, height: 1080, refresh: 60 };

    /// Gestionnaire sur un écran simulé que le test peut changer, et le fil
    /// des événements qu'il écrit.
    fn simulated(settings: VdSettings) -> (Arc<Manager>, Simulated, Arc<Mutex<Vec<String>>>) {
        let dir = std::env::temp_dir().join(format!("kn-display-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&dir).unwrap();
        let sim = Simulated::default();
        let m = Manager::with_backend(dir, settings, Box::new(sim.clone()));
        let events = Arc::new(Mutex::new(Vec::new()));
        let feed = events.clone();
        m.on_event(Arc::new(move |_: &str, msg: Msg| feed.lock().unwrap().push(msg.to_string())));
        (m, sim, events)
    }

    fn screen_mode(sim: &Simulated) -> Mode {
        sim.screen.lock().unwrap().mode.unwrap()
    }

    const FENETRE: Mode = Mode { width: 1400, height: 900, refresh: 60 };
    const PLACE: Follow = Follow { max_width: 3024, max_height: 1964, scale: 1 };

    fn suivi() -> (Arc<Manager>, Simulated, Arc<Mutex<Vec<String>>>) {
        let (m, sim, events) = simulated(VdSettings::default());
        m.set_follow(Some(PLACE));
        m.start(Origin::App, TV, Some("matthieu".into()), Some("mac".into()), None, Some(PolicyChoice::Restore)).unwrap();
        (m, sim, events)
    }

    /// Assez de temps depuis le dernier changement de taille.
    fn rested(m: &Manager) -> &Manager {
        *m.last_resize.lock().unwrap() = None;
        m
    }

    fn ask(left: bool) -> extra::Ask {
        extra::Ask::new(Mode { width: 2752, height: 2064, refresh: 120 }, left, "iPad", "ipad")
    }

    #[test]
    fn l_ecran_en_plus_vit_a_part_de_la_session() {
        let (m, sim, _) = simulated(VdSettings::default());
        assert!(m.can_extend() && m.extra().is_none());
        let extra = m.extend(&ask(true)).unwrap();
        assert_eq!((m.extra(), extra.mode.refresh), (Some(extra.clone()), 120));
        // Une session commence puis finit : il reste.
        m.start(Origin::App, Mode { width: 1920, height: 1080, refresh: 60 }, None, Some("mac".into()), None, None).unwrap();
        m.stop("fin");
        assert_eq!(sim.screen.lock().unwrap().added.as_ref().map(|a| a.left), Some(true));
        // Un autre le remplace, puis plus rien.
        m.extend(&ask(false)).unwrap();
        m.retract("fin");
        m.retract("encore");
        assert_eq!((m.extra(), sim.screen.lock().unwrap().retracted), (None, 2));
    }

    #[test]
    fn la_ou_la_session_prend_les_ecrans_l_ecran_en_plus_s_en_va() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().extend_alone = true;
        m.extend(&ask(false)).unwrap();
        m.start(Origin::App, Mode { width: 1920, height: 1080, refresh: 60 }, None, Some("mac".into()), None, None).unwrap();
        assert!(m.extra().is_none() && !m.can_extend() && m.extends());
        assert!(m.extend(&ask(false)).is_err());
        m.stop("fin");
        assert!(m.can_extend());
        sim.screen.lock().unwrap().extend_fails = true;
        assert!(m.extend(&ask(false)).is_err() && m.extra().is_none());
    }

    #[test]
    fn au_dela_de_la_place_reservee_l_ecran_est_a_refaire() {
        let (m, _, _) = suivi();
        let mode = |width, height| Mode { width, height, refresh: 60 };
        assert_eq!(m.resize("mac", mode(3840, 2160)).unwrap(), Some(Resize::Rebuild));
        assert_eq!(rested(&m).resize("mac", mode(3024, 1964)).unwrap(), Some(Resize::Changed(mode(3024, 1964))));
    }

    #[test]
    fn deux_changements_trop_rapproches() {
        let (m, sim, _) = suivi();
        let larger = Mode { width: 1600, ..FENETRE };
        assert_eq!(m.resize("mac", FENETRE).unwrap(), Some(Resize::Changed(FENETRE)));
        assert_eq!(m.resize("mac", larger).unwrap(), Some(Resize::TooSoon));
        assert_eq!(sim.screen.lock().unwrap().mode, Some(FENETRE), "rien n'a bougé");
        // Un refus garde sa raison, et ne compte pas pour un changement.
        assert_eq!(m.resize("invite", larger).unwrap(), None);
        *m.last_resize.lock().unwrap() = Some(Instant::now() - RESIZE_GAP);
        assert_eq!(m.resize("mac", larger).unwrap(), Some(Resize::Changed(larger)));
    }

    /// macOS ne répond pas : la session reste ouverte à sa taille, et aucun
    /// retour à l'ancienne n'est envoyé.
    #[test]
    fn une_taille_refusee_par_un_mac_fige_n_insiste_pas() {
        let (m, sim, _) = suivi();
        let before = sim.screen.lock().unwrap().mode.unwrap();
        let asked = sim.screen.lock().unwrap().mode_fixes;
        sim.screen.lock().unwrap().frozen = true;
        let refused = m.resize("mac", FENETRE).unwrap();
        assert!(matches!(&refused, Some(Resize::Failed(kept, _)) if *kept == before), "{refused:?}");
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, asked + 1, "une seule demande");
        assert!(m.owned_by("mac"));
        sim.screen.lock().unwrap().frozen = false;
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Changed(FENETRE)), "la session continue");
    }

    #[test]
    fn l_ecran_suit_la_fenetre_sans_etre_refait() {
        let (m, sim, events) = suivi();
        let built = sim.screen.lock().unwrap().isolations;
        assert_eq!((m.ability("mac"), m.ability("tv")), (Ability::Live, Ability::None));
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Changed(FENETRE)));
        assert_eq!(sim.screen.lock().unwrap().isolations, built, "le même écran");
        // « Remettre » tient la nouvelle taille, pas celle du début.
        let fixes = sim.screen.lock().unwrap().mode_fixes;
        m.watch_tick(Instant::now());
        m.watch_tick(Instant::now() + Duration::from_secs(60));
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, fixes);
        // GNOME rend encore l'ancienne taille et rallume un écran : la veille attend.
        assert_eq!(rested(&m).resize("mac", Mode { width: 1600, ..FENETRE }).unwrap(), Some(Resize::Changed(Mode { width: 1600, ..FENETRE })));
        // Remises du mode et isolements, sous un seul verrou.
        let done = || {
            let screen = sim.screen.lock().unwrap();
            (screen.mode_fixes, screen.isolations)
        };
        let before = done();
        {
            let mut screen = sim.screen.lock().unwrap();
            screen.mode = Some(FENETRE);
            screen.others = 1;
        }
        m.watch_tick(Instant::now());
        m.watch_tick(Instant::now() + Duration::from_secs(3));
        assert_eq!(done(), before);
        assert!(rested(&m).resize("mac", FENETRE).unwrap().is_some());
        sim.screen.lock().unwrap().others = 0;
        let built = sim.screen.lock().unwrap().isolations;
        assert!(events.lock().unwrap().is_empty(), "rien au fil : personne n'a changé de définition");
        // Une reprise de la session, à la même taille, garde l'écran.
        m.set_follow(Some(PLACE));
        m.start(Origin::App, FENETRE, Some("matthieu".into()), Some("mac".into()), None, None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().isolations, built);
        assert_eq!(m.ability("mac"), Ability::Live);
    }

    #[test]
    fn un_ecran_sudovda_ne_prend_que_ses_tailles() {
        let sizes = sudovda_sizes(Mode { width: 3440, height: 1440, refresh: 60 });
        assert!([(3440, 1440), (1720, 720), (2580, 1080), (4300, 1800), (5160, 2160), (1920, 1080)].iter().all(|s| sizes.contains(s)), "{sizes:?}");
        // 165 Hz : les tailles courantes n'y sont pas annoncées ; côtés impairs écartés.
        assert_eq!(sudovda_sizes(Mode { width: 1922, height: 1082, refresh: 165 }), [(1922, 1082), (2402, 1352)]);
        let (m, sim, _) = suivi();
        sim.screen.lock().unwrap().fixed_modes = true;
        let Ability::OnRequest(sizes) = m.ability("mac") else { panic!("sur demande") };
        assert!(sizes.contains(&(2880, 1620)));
        let mode = |width, height| Mode { width, height, refresh: 60 };
        assert_eq!(rested(&m).resize("mac", mode(2880, 1620)).unwrap(), Some(Resize::Changed(mode(2880, 1620))));
        // Ses tailles restent celles de sa création, pas de la taille en place.
        assert_eq!(m.ability("mac"), Ability::OnRequest(sizes));
        assert_eq!(rested(&m).resize("mac", mode(2881, 1620)).unwrap(), Some(Resize::Rebuild));
    }

    #[test]
    fn un_mode_refuse_rend_celui_d_avant() {
        let (m, sim, _) = suivi();
        sim.screen.lock().unwrap().refuse_modes = true;
        assert!(matches!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Failed(TV, _))));
        assert_eq!(sim.screen.lock().unwrap().mode, Some(TV));
        sim.screen.lock().unwrap().refuse_modes = false;
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Changed(FENETRE)));
        assert!(rested(&m).resize("mac", Mode { width: 300, ..FENETRE }).is_err(), "hors des bornes");
        assert_eq!(sim.screen.lock().unwrap().mode, Some(FENETRE));
    }

    #[test]
    fn seul_l_appareil_en_session_change_la_taille() {
        let (m, sim, _) = suivi();
        assert_eq!(rested(&m).resize("invite", FENETRE).unwrap(), None);
        m.stop("fin");
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), None);
        // Un écran qui n'a pas été prévu pour ça, plusieurs écrans, un prêt : à refaire.
        m.start(Origin::App, TV, None, Some("mac".into()), None, None).unwrap();
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Rebuild));
        m.set_follow(Some(PLACE));
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(rested(&m).resize("mac", FENETRE).unwrap(), Some(Resize::Rebuild));
        m.stop("fin");
        m.set_follow(Some(PLACE));
        m.start_keeping_others(TV, Some("ami".into()), None).unwrap();
        assert_eq!(rested(&m).resize("ami", FENETRE).unwrap(), Some(Resize::Rebuild));
        assert_eq!(sim.screen.lock().unwrap().mode, Some(TV));
    }

    #[test]
    fn mode_change_en_session_politique_follow() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, Some(PolicyChoice::Follow)).unwrap();
        let t0 = Instant::now();
        m.watch_tick(t0);
        assert_eq!(m.observed().unwrap().mode, TV);
        assert_eq!(m.status()["mode"]["width"], 3840);
        assert_eq!(m.status()["displays"], 1);

        // Un jeu passe l'écran virtuel en 1080p : la console laisse faire et l'annonce une fois.
        sim.screen.lock().unwrap().mode = Some(GAME);
        for i in 0..8 {
            m.watch_tick(t0 + Duration::from_secs(1 + i));
        }
        assert_eq!(screen_mode(&sim), GAME);
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 0);
        assert_eq!(m.observed().unwrap().mode, GAME);
        assert_eq!(m.policy(), Some(ModePolicy::Follow));
        let feed = events.lock().unwrap().clone();
        assert_eq!(feed.len(), 1, "{feed:?}");
        assert!(feed[0].contains("1920 × 1080") && feed[0].contains("laissé tel quel"), "{feed:?}");

        // Un prepare au même mode (Kyber redémarré) ne touche pas au mode en follow.
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, None).unwrap();
        assert_eq!(screen_mode(&sim), GAME);

        // Le jeu rend la main : retour au mode demandé, plus rien à annoncer ;
        // un nouveau changement est annoncé de nouveau.
        sim.screen.lock().unwrap().mode = Some(TV);
        m.watch_tick(t0 + Duration::from_secs(10));
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(11));
        assert_eq!(events.lock().unwrap().len(), 2);
        // 59 Hz pour 60 : le même mode.
        sim.screen.lock().unwrap().mode = Some(Mode { refresh: 59, ..TV });
        m.watch_tick(t0 + Duration::from_secs(12));
        assert_eq!(events.lock().unwrap().len(), 2);
    }

    #[test]
    fn mode_change_en_session_politique_restore() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        let t0 = Instant::now();
        m.watch_tick(t0);
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 0);

        // Le mode change : remis aussitôt.
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(1));
        assert_eq!(screen_mode(&sim), TV);
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 1);
        assert!(events.lock().unwrap()[0].contains("remis en 3840 × 2160"));

        // Le jeu insiste : au plus une remise toutes les 5 s.
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(2));
        m.watch_tick(t0 + Duration::from_secs(5));
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 1);
        assert_eq!(screen_mode(&sim), GAME);
        m.watch_tick(t0 + Duration::from_secs(6));
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 2);
        assert_eq!(screen_mode(&sim), TV);
        // Annoncé une seule fois tant que le mode inattendu est le même.
        assert_eq!(events.lock().unwrap().len(), 1);

        // « Remettre » dans l'app : un prepare au même mode remet tout de suite.
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(7));
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 2);
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 3);
        assert_eq!(screen_mode(&sim), TV);

        // Profil Jeu choisi en session (signal de vie) : la console laisse faire.
        assert!(m.heartbeat(Some("tv"), Some(PolicyChoice::Follow)));
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(20));
        assert_eq!(screen_mode(&sim), GAME);
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 3);
    }

    #[test]
    fn politique_restore_face_a_un_jeu_qui_insiste() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, None, Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        let t0 = Instant::now();
        // Le jeu repasse en 1080p après chaque remise ; la veille voit les deux.
        for i in 0..12u64 {
            let at = t0 + Duration::from_secs(i * 3);
            sim.screen.lock().unwrap().mode = Some(GAME);
            m.watch_tick(at);
            m.watch_tick(at + Duration::from_secs(1));
        }
        // Trois remises, puis la console laisse faire pour le reste de la session.
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 3);
        assert_eq!(m.policy(), Some(ModePolicy::Follow));
        assert_eq!(m.status()["session"]["mode_policy"], "follow");
        let feed = events.lock().unwrap().clone();
        assert!(feed.last().unwrap().contains("laissée telle quelle"), "{feed:?}");
        assert!(feed.len() <= 5, "{feed:?}");
        // Le signal de vie (profil Bureau) ne relance pas la ronde…
        assert!(m.heartbeat(Some("tv"), Some(PolicyChoice::Restore)));
        assert_eq!(m.policy(), Some(ModePolicy::Follow));
        // … « Remettre » dans l'app, si.
        m.start(Origin::App, TV, None, Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        assert_eq!(m.policy(), Some(ModePolicy::Restore));
        assert_eq!(screen_mode(&sim), TV);
    }

    #[test]
    fn profil_sans_politique_revient_au_reglage() {
        let (m, _, _) = simulated(VdSettings::default());
        m.start(Origin::App, TV, None, Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        assert_eq!(m.policy(), Some(ModePolicy::Restore));
        // Profil Max choisi en session : le réglage de la console (follow).
        assert!(m.heartbeat(Some("tv"), Some(PolicyChoice::Default)));
        assert_eq!(m.policy(), Some(ModePolicy::Follow));
    }

    #[test]
    fn politique_par_defaut_du_reglage() {
        let settings = VdSettings { on_mode_change: ModePolicy::Restore, ..VdSettings::default() };
        let (m, sim, _) = simulated(settings);
        // Client sans politique (navigateur, app ancienne) : celle du réglage.
        m.start(Origin::App, TV, None, Some("web".into()), None, None).unwrap();
        assert_eq!(m.policy(), Some(ModePolicy::Restore));
        assert_eq!(m.status()["session"]["mode_policy"], "restore");
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(Instant::now());
        assert_eq!(screen_mode(&sim), TV);
        // Un signal de vie sans politique ne la change pas.
        assert!(m.heartbeat(Some("web"), None));
        assert_eq!(m.policy(), Some(ModePolicy::Restore));
    }

    /// Une session d'une Station Mac à deux écrans, et une veille par seconde.
    fn mac_session(origin: Origin, prepare: impl Fn(&mut SimScreen)) -> (Arc<Manager>, Simulated, Arc<Mutex<Vec<String>>>, impl Fn(std::ops::Range<u64>)) {
        let (m, sim, events) = simulated(VdSettings::default());
        {
            let mut screen = sim.screen.lock().unwrap();
            screen.others = 2;
            prepare(&mut screen);
        }
        m.start(origin, TV, None, Some("tv".into()), None, None).unwrap();
        let (begun, watched) = (Instant::now(), m.clone());
        (m, sim, events, move |seconds| seconds.for_each(|s| watched.watch_tick(begun + Duration::from_secs(s))))
    }

    #[test]
    fn les_ecrans_du_mac_s_eteignent_a_l_ouverture() {
        for origin in [Origin::App, Origin::Test] {
            let (m, sim, events, ticks) = mac_session(origin, |_| {});
            assert_eq!(sim.screen.lock().unwrap().others, 0, "{origin:?}");
            assert!(!m.displays_on());
            // L'essai depuis Admin n'a pas d'appareil pour confirmer une image.
            ticks(0..60);
            let screen = sim.screen.lock().unwrap();
            assert_eq!((screen.others, screen.switch_offs, screen.lights, screen.isolations), (0, 0, 0, 1));
            assert!(events.lock().unwrap().is_empty());
        }
    }

    /// macOS changeait encore ses écrans : la session est ouverte, la veille finit.
    #[test]
    fn la_veille_finit_d_eteindre_un_ecran_par_tour() {
        let (m, sim, events, ticks) = mac_session(Origin::App, |s| s.later = true);
        assert!(m.displays_on());
        ticks(0..1);
        assert_eq!(sim.screen.lock().unwrap().others, 1, "un par tour");
        ticks(1..40);
        let screen = sim.screen.lock().unwrap();
        assert_eq!((screen.others, screen.switch_offs, screen.isolations), (0, 2, 1), "aucun nouvel isolement");
        assert!(events.lock().unwrap().is_empty() && !m.displays_on());
    }

    #[test]
    fn ecrans_du_mac_laisses_allumes() {
        let (m, sim, events, ticks) = mac_session(Origin::App, |s| s.keeps_on = true);
        assert!(m.displays_on());
        ticks(0..300);
        let screen = sim.screen.lock().unwrap();
        assert_eq!((screen.isolations, screen.switch_offs, screen.others), (1, 0, 2), "aucun autre essai");
        let said = events.lock().unwrap();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("pas sûr"), "{said:?}");
    }

    /// Vingt secondes sans image sur l'appareil : les écrans du Mac reviennent, et c'est dit.
    #[test]
    fn sans_image_les_ecrans_du_mac_reviennent() {
        let lights = |sim: &Simulated| sim.screen.lock().unwrap().lights;
        let t = Instant::now;
        let (m, sim, events, ticks) = mac_session(Origin::App, |_| {});
        m.picture("tv", Some(false), t());
        ticks(0..20);
        assert_eq!(lights(&sim), 0);
        ticks(21..60);
        assert_eq!(lights(&sim), 1, "une fois, et rien ne les éteint de nouveau");
        assert_eq!(sim.screen.lock().unwrap().others, 2);
        let said = events.lock().unwrap().clone();
        assert!(said.len() == 1 && said[0].contains("aucune image"), "{said:?}");
        // Une image vue, ou une app qui n'en dit rien : jamais.
        for say in [Some(true), None] {
            let (m, sim, _, ticks) = mac_session(Origin::App, |_| {});
            m.picture("tv", say, t());
            if say.is_some() {
                m.picture("tv", Some(false), t());
            }
            m.picture("autre", Some(false), t());
            ticks(0..60);
            assert_eq!(lights(&sim), 0, "{say:?}");
        }
        // Un autre appareil reprend l'écran : l'image du premier ne compte plus.
        let (m, sim, _, ticks) = mac_session(Origin::App, |_| {});
        m.picture("tv", Some(false), t());
        m.start(Origin::App, TV, None, Some("mac".into()), None, None).unwrap();
        ticks(0..60);
        assert_eq!(lights(&sim), 0, "le nouveau n'a encore rien dit");
        m.picture("mac", Some(false), t());
        ticks(0..60);
        assert_eq!(lights(&sim), 1);
    }

    /// App cachée pendant l'ouverture : le décompte attend son retour.
    #[test]
    fn app_cachee_pas_de_decompte() {
        let (m, sim, _, ticks) = mac_session(Origin::App, |_| {});
        let begun = Instant::now();
        let at = |s| begun + Duration::from_secs(s);
        m.picture("tv", Some(false), at(5));
        ticks(0..10);
        for s in (10..60).step_by(5) {
            m.picture("tv", None, at(s));
            ticks(s..s + 5);
        }
        assert_eq!(sim.screen.lock().unwrap().lights, 0, "cachée");
        // Revenue à 60 s : vingt secondes depuis son dernier silence (55 s).
        m.picture("tv", Some(false), at(60));
        ticks(60..74);
        assert_eq!(sim.screen.lock().unwrap().lights, 0);
        ticks(74..80);
        assert_eq!(sim.screen.lock().unwrap().lights, 1);
    }

    /// Un écran rallumé par macOS, que la Station n'arrive pas à éteindre : elle
    /// ne dit pas « éteint de nouveau ».
    #[test]
    fn eteint_de_nouveau_seulement_si_c_est_vrai() {
        let (_m, sim, events, ticks) = mac_session(Origin::App, |_| {});
        {
            let mut screen = sim.screen.lock().unwrap();
            (screen.others, screen.keeps_on) = (1, true);
        }
        ticks(0..30);
        let said = events.lock().unwrap().clone();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("pas sûr"), "{said:?}");
    }

    #[test]
    fn ecran_physique_revenu_en_session() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().isolations, 1);
        let t0 = Instant::now();

        // Un jeu a choisi 1080p, puis Windows rallume l'écran physique.
        sim.screen.lock().unwrap().mode = Some(GAME);
        sim.screen.lock().unwrap().others = 1;
        m.watch_tick(t0);
        assert_eq!(m.observed().unwrap().displays, 2);
        assert_eq!(m.status()["displays"], 2);
        // Pas avant 2 s de stabilité.
        m.watch_tick(t0 + Duration::from_millis(1500));
        assert_eq!(sim.screen.lock().unwrap().isolations, 1);
        m.watch_tick(t0 + Duration::from_secs(2));
        {
            let screen = sim.screen.lock().unwrap();
            assert_eq!(screen.isolations, 2);
            assert_eq!(screen.others, 0);
            // Politique follow : le mode choisi par le jeu est gardé.
            assert_eq!(screen.mode, Some(GAME));
        }
        assert!(events.lock().unwrap().iter().any(|e| e.contains("rallumé")), "{:?}", events.lock().unwrap());

        // Un écran qui clignote (rallumé moins de 2 s) est laissé tranquille.
        sim.screen.lock().unwrap().others = 1;
        m.watch_tick(t0 + Duration::from_secs(3));
        sim.screen.lock().unwrap().others = 0;
        m.watch_tick(t0 + Duration::from_secs(4));
        sim.screen.lock().unwrap().others = 1;
        m.watch_tick(t0 + Duration::from_secs(5));
        // Stable depuis 2 s, mais au plus un isolement toutes les 10 s.
        m.watch_tick(t0 + Duration::from_secs(7));
        assert_eq!(sim.screen.lock().unwrap().isolations, 2);
        m.watch_tick(t0 + Duration::from_secs(12));
        assert_eq!(sim.screen.lock().unwrap().isolations, 3);

        // Fin de session : plus de veille.
        m.stop("fin du test");
        assert!(m.observed().is_none());
        assert!(!sim.screen.lock().unwrap().watching);
        assert!(m.status()["mode"].is_null());
    }

    #[test]
    fn ecran_physique_qui_revient_sans_cesse() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        let t0 = Instant::now();
        // Windows le rallume juste après chaque isolement.
        for i in 0..40u64 {
            sim.screen.lock().unwrap().others = 1;
            m.watch_tick(t0 + Duration::from_secs(i * 3));
        }
        // Cinq isolements en deux minutes, puis la console renonce, une seule annonce.
        assert_eq!(sim.screen.lock().unwrap().isolations, 1 + 5);
        let feed = events.lock().unwrap().clone();
        assert_eq!(feed.iter().filter(|e| e.contains("sans cesse")).count(), 1, "{feed:?}");
    }

    #[test]
    fn ecran_physique_qui_ne_s_eteint_pas() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        sim.screen.lock().unwrap().isolate_fails = true;
        sim.screen.lock().unwrap().others = 1;
        let t0 = Instant::now();
        let attempts = |sim: &Simulated| sim.screen.lock().unwrap().isolate_attempts - 1;
        // Premier essai après 2 s de stabilité, puis 20 s et 40 s plus tard.
        m.watch_tick(t0);
        m.watch_tick(t0 + Duration::from_secs(2));
        assert_eq!(attempts(&sim), 1);
        m.watch_tick(t0 + Duration::from_secs(21));
        assert_eq!(attempts(&sim), 1);
        m.watch_tick(t0 + Duration::from_secs(22));
        assert_eq!(attempts(&sim), 2);
        m.watch_tick(t0 + Duration::from_secs(61));
        assert_eq!(attempts(&sim), 2);
        m.watch_tick(t0 + Duration::from_secs(62));
        assert_eq!(attempts(&sim), 3);
        // Puis plus rien : la console a renoncé, deux annonces en tout.
        for i in 63..400u64 {
            m.watch_tick(t0 + Duration::from_secs(i));
        }
        assert_eq!(attempts(&sim), 3);
        let feed = events.lock().unwrap().clone();
        assert_eq!(feed.len(), 2, "{feed:?}");
        assert!(feed[1].contains("trois essais"), "{feed:?}");
    }

    #[test]
    fn ecran_physique_revenu_politique_restore() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start(Origin::App, TV, None, Some("tv".into()), None, Some(PolicyChoice::Restore)).unwrap();
        let t0 = Instant::now();
        sim.screen.lock().unwrap().others = 2;
        sim.screen.lock().unwrap().mode = Some(GAME);
        m.watch_tick(t0);
        m.watch_tick(t0 + Duration::from_secs(2));
        // L'isolement remet aussi le mode de la session.
        let screen = sim.screen.lock().unwrap();
        assert_eq!((screen.isolations, screen.others, screen.mode), (2, 0, Some(TV)));
    }

    #[test]
    fn une_app_garde_son_ecran_face_au_declenchement_automatique() {
        let m = manager();
        m.start(Origin::App, MAC, Some("matthieu".into()), Some("mac".into()), None, None).unwrap();
        // Le fil de surveillance (mode par défaut) ne remplace pas l'écran de l'app.
        m.start(Origin::Auto, TV, None, None, None, None).unwrap();
        let status = m.status();
        assert_eq!(status["session"]["mode"]["width"], 3456);
        assert_eq!(status["session"]["origin"], "app");
        // Même mode en « Auto » : l'origine reste celle de l'app.
        m.start(Origin::Auto, MAC, None, None, None, None).unwrap();
        assert_eq!(m.status()["session"]["origin"], "app");
        // Un essai depuis la console est refusé pendant la session de l'app.
        assert!(m.start(Origin::Test, TV, None, None, Some(Duration::from_secs(5)), None).is_err());
    }

    #[test]
    fn signal_de_vie_du_proprietaire_seulement() {
        let m = manager();
        assert!(!m.heartbeat(Some("mac"), None));
        m.start(Origin::App, MAC, Some("matthieu".into()), Some("mac".into()), None, None).unwrap();
        assert!(m.heartbeat(Some("mac"), None));
        assert!(m.owned_by("mac"));
        // Un autre appareil prend la main : le premier n'a plus « son » écran.
        m.start(Origin::App, TV, Some("matthieu".into()), Some("tv".into()), None, None).unwrap();
        assert!(!m.heartbeat(Some("mac"), None));
        assert!(m.heartbeat(Some("tv"), None));
        // Une app d'avant 0.2.5 (sans identifiant) est crue sur parole.
        assert!(m.heartbeat(None, None));
        m.stop("fin du test");
        assert!(!m.heartbeat(Some("tv"), None));
    }

    // --- Multi-écrans ---

    fn scr(width: u32, height: u32, refresh: u32, x: i32, y: i32, primary: bool) -> Screen {
        Screen { width, height, refresh, x, y, primary }
    }

    /// L'ordinateur d'essai de l'auteur : XG32UQ au centre, Studio Display à
    /// droite, MacBook Pro à gauche, plus bas.
    fn trois_ecrans() -> Vec<Screen> {
        vec![
            scr(3840, 2160, 160, 0, 0, true),
            scr(5120, 2880, 60, 3840, 0, false),
            scr(3456, 2234, 60, -3456, 400, false),
        ]
    }

    fn refus(screens: &[Screen]) -> String {
        validate_screens(screens).unwrap_err().to_string()
    }

    #[test]
    fn dispositions_valides() {
        validate_screens(&trois_ecrans()).unwrap();
        validate_screens(&[scr(1920, 1080, 60, 0, 0, true)]).unwrap();
        // Au-dessus, décalé ; quatre écrans en carré.
        validate_screens(&[scr(1920, 1080, 60, 0, 0, true), scr(2560, 1440, 60, -300, -1440, false)]).unwrap();
        validate_screens(&[
            scr(1920, 1080, 60, 0, 0, true),
            scr(1920, 1080, 60, 1920, 0, false),
            scr(1920, 1080, 60, 0, 1080, false),
            scr(1920, 1080, 60, 1920, 1080, false),
        ])
        .unwrap();
        // Relié par un voisin, pas directement au principal.
        validate_screens(&[
            scr(1920, 1080, 60, 0, 0, true),
            scr(1920, 1080, 60, 1920, 0, false),
            scr(1920, 1080, 60, 3840, 500, false),
        ])
        .unwrap();
    }

    #[test]
    fn dispositions_refusees() {
        let p = scr(1920, 1080, 60, 0, 0, true);
        assert!(refus(&[]).contains("1 à 4"));
        let cinq: Vec<Screen> =
            std::iter::once(p).chain((1..5).map(|i| scr(1920, 1080, 60, 1920 * i, 0, false))).collect();
        assert!(refus(&cinq).contains("1 à 4"));
        // Aucun ou deux principaux.
        assert!(refus(&[scr(1920, 1080, 60, 0, 0, false)]).contains("principal"));
        assert!(refus(&[p, scr(1920, 1080, 60, 1920, 0, true)]).contains("principal"));
        // Principal ailleurs qu'en (0, 0).
        assert!(refus(&[scr(1920, 1080, 60, 10, 0, true)]).contains("(0, 0)"));
        // Mode hors limites.
        assert!(refus(&[p, scr(8000, 1080, 60, 1920, 0, false)]).contains("résolution"));
        assert!(refus(&[p, scr(1920, 1080, 10, 1920, 0, false)]).contains("fréquence"));
        // Chevauchement.
        assert!(refus(&[p, scr(1920, 1080, 60, 1000, 0, false)]).contains("chevauchent"));
        // Coin contre coin, écart, chaîne coupée.
        assert!(refus(&[p, scr(1920, 1080, 60, 1920, 1080, false)]).contains("bord"));
        assert!(refus(&[p, scr(1920, 1080, 60, 1921, 0, false)]).contains("bord"));
        assert!(refus(&[p, scr(1920, 1080, 60, 1920, 1080, false), scr(1920, 1080, 60, -1920, 1080, false)]).contains("bord"));
    }

    #[test]
    fn arguments_de_l_agent() {
        let p = Placement {
            created: Created { luid_low: 4_000_000_000, luid_high: -2, target: 257 },
            mode: Mode { width: 3456, height: 2234, refresh: 60 },
            x: -3456,
            y: 400,
        };
        assert_eq!(p.to_arg(), "4000000000,-2,257,3456,2234,60,-3456,400");
        assert_eq!(Placement::parse(&p.to_arg()).unwrap(), p);
        assert_eq!(Created::parse(&p.created.to_arg()).unwrap(), p.created);
        assert!(Placement::parse("1,2,3").is_err());
        assert!(Created::parse("1,x,3").is_err());
        assert!(Created::parse("-1,0,0").is_err());
    }

    #[test]
    fn ecran_impose_reste_colle() {
        let created = Created { luid_low: 0, luid_high: 0, target: 0 };
        let at = |w, h, x, y| Placement { created, mode: Mode { width: w, height: h, refresh: 60 }, x, y };
        // MacBook à gauche, mis en 3840 × 2160 par Windows : bord droit gardé.
        assert_eq!(at(3456, 2234, -3456, 322).anchored(3840, 2160), (-3840, 322));
        // À droite : bord gauche gardé, rien ne bouge.
        assert_eq!(at(5120, 2880, 3840, 0).anchored(3840, 2160), (3840, 0));
        // Au-dessus : bord bas gardé.
        assert_eq!(at(2560, 1440, 0, -1440).anchored(1920, 1080), (0, -1080));
        // En dessous, à gauche du bord : seul x suit.
        assert_eq!(at(1920, 1080, -1920, 2160).anchored(1280, 720), (-1280, 2160));
    }

    #[test]
    fn autre_serveur_de_streaming() {
        assert_eq!(other_streamer("sunshine.exe"), Some("Sunshine ou Apollo"));
        assert_eq!(other_streamer("SunshineSvc.exe"), Some("Sunshine ou Apollo"));
        assert_eq!(other_streamer("parsecd.exe"), Some("Parsec"));
        assert_eq!(other_streamer("kyber-admin.exe"), None);
        // Repéré au début d'une session à plusieurs écrans, sans rien bloquer.
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().processes = vec!["explorer.exe".into(), "sunshine.exe".into()];
        assert!(m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).is_ok());
    }

    #[test]
    fn mesure_du_pointeur_au_journal() {
        assert_eq!(shown_label(&json!({ "px": 72, "scale": 150, "logical": 48 })), "72 px réels à 150 %, soit 48 px logiques");
        assert_eq!(shown_label(&Value::Null), "illisible");
    }

    #[test]
    fn cran_du_pointeur_selon_l_echelle() {
        // Le premier cran qui dépasse 64 pixels réels.
        assert_eq!(pointer_step(150), (2, 48)); // 72 px
        assert_eq!(pointer_step(100), (4, 80));
        assert_eq!(pointer_step(125), (3, 64)); // 80 px
        assert_eq!(pointer_step(175), (2, 48)); // 84 px
        assert_eq!(pointer_step(200), (2, 48)); // 96 px (32 × 2 = 64 : pas assez)
        assert_eq!(pointer_step(300), (1, 32)); // 96 px : la taille de base suffit
        assert_eq!(pointer_step(0), (4, 80)); // échelle inconnue : 100 %
    }

    #[test]
    fn pointeur_agrandi_le_temps_d_une_session_a_plusieurs_ecrans() {
        let (m, sim, _) = simulated(VdSettings::default());
        // Un écran : rien ne change.
        m.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, None);
        m.stop("fin du test");
        // Trois écrans à 150 % : cran 2, taille d'origine notée.
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        assert!(m.pointer_path().exists());
        // Mêmes écrans redemandés : rien ne bouge.
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        // Fin de session : taille rendue (valeur absente à l'origine), fichier retiré.
        m.stop("fin du test");
        assert_eq!(sim.screen.lock().unwrap().pointer_base, None);
        assert!(!m.pointer_path().exists());

        // Pointeur déjà grand (cran 3) : laissé tel quel, rien à rendre.
        sim.screen.lock().unwrap().pointer_base = Some(64);
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(64));
        assert!(!m.pointer_path().exists());
        m.stop("fin du test");
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(64));
    }

    #[test]
    fn taille_du_pointeur_rendue_apres_un_plantage() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().pointer_base = Some(32);
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        // Notée pour ce compte avant l'agrandissement.
        assert_eq!(m.read_pointer_records().users[SIM_SID].previous_base, Some(32));
        // Admin s'arrête net ; au redémarrage, personne n'est encore connecté à Windows.
        sim.screen.lock().unwrap().pointer_fails = true;
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        assert!(again.pointer_path().exists());
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        again.retry_pointer();
        assert!(again.pointer_path().exists());
        // L'utilisateur se connecte : une session à un écran n'y touche pas,
        // la remise au repos la rend.
        sim.screen.lock().unwrap().pointer_fails = false;
        again.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        again.retry_pointer();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(32));
        assert!(!again.pointer_path().exists());
        again.stop("fin du test");
        // Pendant une session à plusieurs écrans, la remise au repos attend.
        again.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        again.retry_pointer();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        again.stop("fin du test");
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(32));
    }

    #[test]
    fn taille_du_pointeur_rendue_a_son_seul_compte() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        // Un autre compte est à la console à la fin : la fiche attend le sien.
        sim.screen.lock().unwrap().console_sid = Some("S-1-5-21-0-0-0-1002".into());
        m.stop("fin du test");
        m.retry_pointer();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(48));
        assert!(m.read_pointer_records().users.contains_key(SIM_SID));
        // Le compte revient : rendue au repos.
        sim.screen.lock().unwrap().console_sid = None;
        *m.pointer_retry_after.lock().unwrap() = None;
        m.retry_pointer();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, None);
        assert!(!m.pointer_path().exists());
        // Fiche d'avant la 0.6.0, sans compte : rendue au compte connecté.
        std::fs::write(m.pointer_path(), br#"{"previous_base":32,"previous_size":null}"#).unwrap();
        sim.screen.lock().unwrap().pointer_base = Some(48);
        m.retry_pointer();
        assert_eq!(sim.screen.lock().unwrap().pointer_base, Some(32));
        assert!(!m.pointer_path().exists());
    }

    #[test]
    fn capture_wgc_des_ecrans_secondaires() {
        let (m, sim, _) = simulated(VdSettings::default());
        // Un écran : pas de WGC.
        m.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        assert!(sim.screen.lock().unwrap().wgc.is_empty());
        m.stop("fin du test");
        // Trois écrans : les deux secondaires, pas le principal.
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().wgc, vec![sim_gdi_name(1), sim_gdi_name(2)]);
        // Fin de session : captures arrêtées.
        m.stop("fin du test");
        assert!(sim.screen.lock().unwrap().wgc.is_empty());
    }

    #[test]
    fn identifiants_des_ecrans() {
        assert_eq!(&slot_guid(0), b"KyberNow-Display");
        assert_eq!(&slot_guid(1), b"02-KyberNow-Disp");
        assert_eq!(&slot_guid(3), b"04-KyberNow-Disp");
        let all: Vec<_> = (0..MAX_SCREENS).map(slot_guid).collect();
        for (i, g) in all.iter().enumerate() {
            assert!(!all[i + 1..].contains(g));
            // Numéro de série de l'EDID (4 premiers octets) propre à chaque écran.
            assert!(!all[i + 1..].iter().any(|o| o[..4] == g[..4]));
        }
    }

    #[test]
    fn session_a_trois_ecrans() {
        let (m, sim, events) = simulated(VdSettings::default());
        let started = m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        // Dans l'ordre de la demande, à leur mode et à leur place.
        assert_eq!(started.screens, trois_ecrans().into_iter().map(Some).collect::<Vec<_>>());
        assert_eq!(started.applied["width"], 3840);
        assert!(started.applied.get("screens").is_none());
        assert!(m.alive.load(Ordering::SeqCst));
        {
            let screen = sim.screen.lock().unwrap();
            assert_eq!(screen.exists(), 3);
            assert_eq!(screen.isolations, 1);
            assert_eq!(screen.last_isolate, vec![(0, 0, 0), (1, 3840, 0), (2, -3456, 400)]);
            assert_eq!(screen.watched, vec![0, 1, 2]);
        }
        let record: Record = serde_json::from_slice(&std::fs::read(m.record_path()).unwrap()).unwrap();
        assert_eq!(record.guids(), vec![slot_guid(0), slot_guid(1), slot_guid(2)]);

        m.watch_tick(Instant::now());
        let status = m.status();
        assert_eq!(status["displays"], 3);
        assert_eq!(status["session"]["mode"]["refresh"], 160);
        assert_eq!(status["session"]["screens"].as_array().unwrap().len(), 3);
        assert_eq!(status["session"]["screens"][1]["width"], 5120);
        assert_eq!(status["session"]["screens"][2]["x"], -3456);
        assert_eq!(status["session"]["screens"][0]["primary"], true);
        assert!(status["session"]["screens"][1].get("primary").is_none());
        assert!(events.lock().unwrap().is_empty());

        // Kyber redémarré : mêmes écrans redemandés, la session continue.
        let again = m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(again.screens, started.screens);
        assert_eq!(sim.screen.lock().unwrap().isolations, 1);

        // Deux écrans seulement (Studio Display débranché) : la session se refait.
        let deux = trois_ecrans()[..2].to_vec();
        let started = m.start_screens(Origin::App, deux, None, Some("mac".into()), None).unwrap();
        assert_eq!(started.screens.len(), 2);
        assert_eq!(sim.screen.lock().unwrap().exists(), 2);
        assert_eq!(sim.screen.lock().unwrap().isolations, 2);

        // Fin de session : tous les écrans retirés.
        m.stop("fin du test");
        assert_eq!(sim.screen.lock().unwrap().exists(), 0);
        assert!(!m.alive.load(Ordering::SeqCst));
        assert!(!m.record_path().exists());
    }

    #[test]
    fn principal_donne_en_dernier() {
        let (m, sim, _) = simulated(VdSettings::default());
        let mut screens = trois_ecrans();
        screens.rotate_left(1);
        let started = m.start_screens(Origin::App, screens.clone(), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.screens, screens.iter().copied().map(Some).collect::<Vec<_>>());
        // Le principal est créé le premier, avec l'identifiant de toujours.
        assert_eq!(sim.screen.lock().unwrap().mode.unwrap().refresh, 160);
        assert_eq!(sim.screen.lock().unwrap().last_isolate[0], (0, 0, 0));
        assert_eq!(m.status()["session"]["mode"]["refresh"], 160);
    }

    #[test]
    fn un_ecran_refuse_par_le_pilote() {
        let (m, sim, events) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().create_fails = vec![1];
        let started = m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.screens[0], Some(trois_ecrans()[0]));
        assert_eq!(started.screens[1], None);
        assert_eq!(started.screens[2], Some(trois_ecrans()[2]));
        assert_eq!(sim.screen.lock().unwrap().watched, vec![0, 2]);
        let feed = events.lock().unwrap().clone();
        assert_eq!(feed.len(), 1, "{feed:?}");
        assert!(feed[0].contains("1 des 3"), "{feed:?}");

        // La veille suit l'écran 2 au deuxième rang de la session.
        sim.screen.lock().unwrap().extra[1] = Some(GAME);
        m.watch_tick(Instant::now());
        assert_eq!(m.status()["session"]["screens"][1]["width"], 1920);
    }

    #[test]
    fn ecran_principal_refuse_par_le_pilote() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().create_fails = vec![0];
        assert!(m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).is_err());
        assert_eq!(sim.screen.lock().unwrap().exists(), 0);
        assert!(m.status()["session"].is_null());
        assert!(!m.alive.load(Ordering::SeqCst));
    }

    #[test]
    fn un_ecran_que_windows_n_active_pas() {
        let (m, sim, events) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().inactive = vec![1, 2];
        let started = m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.screens, vec![Some(trois_ecrans()[0]), None, None]);
        // Retirés du pilote et du fichier de session.
        assert_eq!(sim.screen.lock().unwrap().exists(), 1);
        let record: Record = serde_json::from_slice(&std::fs::read(m.record_path()).unwrap()).unwrap();
        assert_eq!(record.guids(), vec![slot_guid(0)]);
        assert!(events.lock().unwrap()[0].contains("2 des 3"));
    }

    #[test]
    fn isolement_rate_retire_tous_les_ecrans() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().isolate_fails = true;
        assert!(m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).is_err());
        assert_eq!(sim.screen.lock().unwrap().exists(), 0);
        assert!(!m.record_path().exists());
    }

    #[test]
    fn politique_restore_sur_chaque_ecran() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), Some(PolicyChoice::Restore)).unwrap();
        let t0 = Instant::now();
        m.watch_tick(t0);
        // Le Studio Display passe en 1080p : remis, sans toucher aux autres.
        sim.screen.lock().unwrap().extra[0] = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(1));
        {
            let screen = sim.screen.lock().unwrap();
            assert_eq!(screen.mode_fixes, 1);
            assert_eq!(screen.extra[0], Some(trois_ecrans()[1].mode()));
            assert_eq!(screen.mode.unwrap().refresh, 160);
        }
        assert!(events.lock().unwrap()[0].contains("remis en 5120 × 2880"));
        // Deux écrans changés au même tour : une seule remise comptée.
        sim.screen.lock().unwrap().mode = Some(GAME);
        sim.screen.lock().unwrap().extra[1] = Some(GAME);
        m.watch_tick(t0 + Duration::from_secs(7));
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 3);
        assert_eq!(m.session.lock().unwrap().as_ref().unwrap().mode_fixes.len(), 2);
    }

    #[test]
    fn politique_restore_une_remise_au_plus_si_windows_garde_son_mode() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), Some(PolicyChoice::Restore)).unwrap();
        // Windows passe le 5K en 3840 × 2160 à 59 Hz et refuse d'y revenir.
        let kept = Mode { width: 3840, height: 2160, refresh: 59 };
        sim.screen.lock().unwrap().extra[0] = Some(kept);
        sim.screen.lock().unwrap().refuse_modes = true;
        let t0 = Instant::now();
        for i in 0..120u64 {
            m.watch_tick(t0 + Duration::from_secs(i));
        }
        // Une seule remise ; le mode gardé par Windows devient la référence.
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 1);
        assert_eq!(m.status()["session"]["screens"][1]["width"], 3840);
        assert_eq!(events.lock().unwrap().len(), 1, "{:?}", events.lock().unwrap());
        // Un prepare au même mode (« Remettre ») ne relance rien : la référence est le mode gardé.
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), Some(PolicyChoice::Restore)).unwrap();
        for i in 120..180u64 {
            m.watch_tick(t0 + Duration::from_secs(i));
        }
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 1);
    }

    #[test]
    fn politique_follow_sur_un_ecran_secondaire() {
        let (m, sim, events) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), Some(PolicyChoice::Follow)).unwrap();
        sim.screen.lock().unwrap().extra[1] = Some(GAME);
        for i in 0..5 {
            m.watch_tick(Instant::now() + Duration::from_secs(i));
        }
        assert_eq!(sim.screen.lock().unwrap().mode_fixes, 0);
        assert_eq!(events.lock().unwrap().len(), 1);
        assert_eq!(m.status()["session"]["screens"][2]["width"], 1920);
    }

    #[test]
    fn ecran_physique_revenu_en_session_a_plusieurs_ecrans() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), Some(PolicyChoice::Follow)).unwrap();
        let t0 = Instant::now();
        sim.screen.lock().unwrap().others = 1;
        sim.screen.lock().unwrap().extra[0] = Some(GAME);
        m.watch_tick(t0);
        assert_eq!(m.status()["displays"], 4);
        m.watch_tick(t0 + Duration::from_secs(2));
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.isolations, 2);
        assert_eq!(screen.others, 0);
        // Tous les écrans reprennent leur mode et leur place.
        assert_eq!(screen.last_isolate, vec![(0, 0, 0), (1, 3840, 0), (2, -3456, 400)]);
        assert_eq!(screen.extra[0], Some(trois_ecrans()[1].mode()));
    }

    #[test]
    fn reprise_apres_plantage_retire_tous_les_ecrans() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        // Le service redémarre sans avoir fini la session.
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        assert_eq!(sim.screen.lock().unwrap().exists(), 0);
        assert!(!again.record_path().exists());
        // Fichier d'une version à un écran.
        let old: Record = serde_json::from_str(&format!("{{\"guid\":\"{}\"}}", hex::encode(slot_guid(0)))).unwrap();
        assert_eq!(old.guids(), vec![slot_guid(0)]);
    }

    #[test]
    fn session_a_un_ecran_sans_changement() {
        let (m, sim, _) = simulated(VdSettings::default());
        let applied = m.start(Origin::App, TV, None, Some("tv".into()), None, None).unwrap();
        assert!(applied.get("screens").is_none());
        assert_eq!(sim.screen.lock().unwrap().exists(), 1);
        // Une liste d'un seul écran : la même session.
        let started = m.start_screens(Origin::App, vec![Screen::single(TV)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.screens, vec![Some(Screen::single(TV))]);
        assert_eq!(sim.screen.lock().unwrap().isolations, 1);
        let record: Record = serde_json::from_slice(&std::fs::read(m.record_path()).unwrap()).unwrap();
        assert!(record.guids.is_empty());
    }

    // --- HDR (docs/hdr.md) ---------------------------------------------------

    /// HDR voulu pour chaque écran, aux valeurs par défaut.
    fn on(list: &[bool]) -> Vec<HdrWish> {
        list.iter().map(|on| on.then(hdr::ScreenLuminance::default)).collect()
    }

    fn hdr_file(m: &Manager) -> Option<HdrRecords> {
        std::fs::read(m.hdr_path()).ok().map(|b| serde_json::from_slice(&b).unwrap())
    }

    #[test]
    fn hdr_allume_avant_les_captures_wgc_et_remis_a_la_fin() {
        let (m, sim, _) = simulated(VdSettings::default());
        let started = m.start_screens_hdr(Origin::App, trois_ecrans(), &on(&[true, false, true]), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true, false, true]);
        {
            let screen = sim.screen.lock().unwrap();
            assert_eq!(&screen.hdr[..3], &[true, false, true]);
            // Une seule bascule, avant la capture des écrans secondaires.
            assert_eq!(screen.steps, vec!["hdr", "wgc"]);
            // L'écran laissé en SDR n'est même pas demandé.
            assert_eq!(screen.hdr_calls, vec![vec![(0, true), (2, true)]]);
        }
        // État d'origine noté pour les deux écrans passés en HDR.
        let noted = hdr_file(&m).unwrap();
        assert_eq!(noted.screens.len(), 2);
        assert!(noted.screens.iter().all(|r| !r.original));
        assert_eq!(m.status()["session"]["hdr"], json!([true, false, true]));
        // Fin de session : HDR remis comme avant (Windows le garde pour la prochaine fois).
        m.stop("fin du test");
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.hdr_memory, [false; MAX_SCREENS]);
        assert_eq!(screen.hdr_calls.last().unwrap(), &vec![(0, false), (2, false)]);
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn sans_hdr_demande_rien_ne_change() {
        let (m, sim, _) = simulated(VdSettings::default());
        let started = m.start_screens(Origin::App, trois_ecrans(), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false, false, false]);
        m.stop("fin du test");
        let screen = sim.screen.lock().unwrap();
        assert!(screen.hdr_calls.is_empty(), "aucun appel à l'agent HDR pour une session en SDR");
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn hdr_refuse_la_session_continue_en_sdr() {
        // Écran sans HDR possible.
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().hdr_unsupported = vec![0];
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false]);
        assert!(!m.hdr_path().exists());
        m.stop("fin du test");
        // Windows ne confirme pas en 2 s.
        sim.screen.lock().unwrap().hdr_unsupported.clear();
        sim.screen.lock().unwrap().hdr_unconfirmed = true;
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false]);
        m.stop("fin du test");
        // L'agent ne répond pas : la session démarre quand même.
        sim.screen.lock().unwrap().hdr_unconfirmed = false;
        sim.screen.lock().unwrap().hdr_fails = true;
        let started = m.start_screens_hdr(Origin::App, trois_ecrans(), &on(&[true, true, true]), None, Some("mac".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false, false, false]);
        assert_eq!(sim.screen.lock().unwrap().exists(), 3);
    }

    #[test]
    fn hdr_bascule_en_session() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, trois_ecrans(), &on(&[false, false, false]), None, Some("mac".into()), None).unwrap();
        let wgc_starts = |sim: &Simulated| sim.screen.lock().unwrap().steps.iter().filter(|s| **s == "wgc").count();
        assert_eq!(wgc_starts(&sim), 1);
        // Seul l'appareil de la session.
        assert_eq!(m.set_session_hdr("tv", &on(&[true, true, true])), None);
        // L'écran principal : la capture WGC des secondaires ne bouge pas.
        assert_eq!(m.set_session_hdr("mac", &on(&[true, false, false])), Some(vec![true, false, false]));
        assert_eq!(wgc_starts(&sim), 1);
        assert_eq!(hdr_file(&m).unwrap().screens.len(), 1);
        // Un écran secondaire : sa capture WGC est relancée, après la bascule.
        assert_eq!(m.set_session_hdr("mac", &on(&[true, true, false])), Some(vec![true, true, false]));
        assert_eq!(wgc_starts(&sim), 2);
        assert_eq!(sim.screen.lock().unwrap().steps.last(), Some(&"wgc"));
        // Rien à changer : pas d'appel à l'agent.
        let calls = sim.screen.lock().unwrap().hdr_calls.len();
        assert_eq!(m.set_session_hdr("mac", &on(&[true, true, false])), Some(vec![true, true, false]));
        assert_eq!(sim.screen.lock().unwrap().hdr_calls.len(), calls);
        // Retour en SDR : plus rien à remettre à la fin.
        assert_eq!(m.set_session_hdr("mac", &on(&[false, false, false])), Some(vec![false, false, false]));
        assert!(!m.hdr_path().exists());
        let calls = sim.screen.lock().unwrap().hdr_calls.len();
        m.stop("fin du test");
        assert_eq!(sim.screen.lock().unwrap().hdr_calls.len(), calls, "rien à remettre");
    }

    #[test]
    fn hdr_des_memes_ecrans_redemandes() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[false]), None, Some("tv".into()), None).unwrap();
        // L'app se reconnecte, cette fois en HDR : même écran, HDR changé.
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true]);
        assert_eq!(sim.screen.lock().unwrap().created.len(), 1, "écran gardé");
        // Le déclenchement automatique ne touche pas au HDR d'une app.
        m.start(Origin::Auto, TV, None, None, None, None).unwrap();
        assert!(sim.screen.lock().unwrap().hdr[0]);
        assert_eq!(m.status()["session"]["hdr"], json!([true]));
    }

    #[test]
    fn hdr_remis_apres_un_plantage() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, trois_ecrans(), &on(&[true, true, false]), None, Some("mac".into()), None).unwrap();
        // Le service redémarre sans avoir fini la session : les écrans existent encore.
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.hdr_memory, [false; MAX_SCREENS]);
        assert_eq!(screen.exists(), 0);
        assert!(!again.hdr_path().exists());
    }

    #[test]
    fn hdr_remis_a_la_creation_suivante_si_l_ecran_a_disparu() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        // Plantage, puis le chien de garde du pilote retire l'écran.
        let _ = sim.remove(slot_guid(0));
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        // Rien à remettre tant que l'écran n'existe pas : l'état d'origine reste noté.
        assert_eq!(hdr_file(&again).unwrap().screens.len(), 1);
        assert!(sim.screen.lock().unwrap().hdr_memory[0], "Windows garde le HDR de l'écran");
        // Session suivante, en SDR : l'écran recréé revient en SDR dès sa création.
        let started = again.start_screens(Origin::App, vec![Screen::single(TV)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false]);
        assert!(!sim.screen.lock().unwrap().hdr_memory[0]);
        assert!(!again.hdr_path().exists());
    }

    #[test]
    fn hdr_d_origine_garde_d_une_session_a_l_autre() {
        // Un écran que Windows a gardé en HDR (session interrompue) : la
        // session suivante en HDR n'y change rien, et la fin le remet en SDR.
        let (m, sim, _) = simulated(VdSettings::default());
        m.write_hdr_records(vec![HdrRecord { guid: hex::encode(slot_guid(0)), original: false, created: Created { luid_low: 0, luid_high: 0, target: 0 }, color: None, check: None }]);
        sim.screen.lock().unwrap().hdr_memory[0] = true;
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true]);
        assert_eq!(hdr_file(&m).unwrap().screens.len(), 1);
        m.stop("fin du test");
        assert!(!sim.screen.lock().unwrap().hdr_memory[0]);
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn hdr_de_l_ecran_du_pc_sans_ecran_virtuel() {
        let (m, sim, _) = simulated(VdSettings::default());
        assert!(!m.display_hdr());
        sim.screen.lock().unwrap().physical_hdr = true;
        assert!(m.display_hdr());
        assert!(sim.screen.lock().unwrap().hdr_calls.is_empty(), "rien de changé sur l'écran du PC");
    }

    #[test]
    fn reglage_et_arguments_hdr() {
        assert_eq!(VdSettings::default().hdr, HdrSetting::Auto);
        let old: VdSettings = toml::from_str("trigger = \"apps\"").unwrap();
        assert_eq!(old.hdr, HdrSetting::Auto);
        let never: VdSettings = toml::from_str("hdr = \"never\"").unwrap();
        assert_eq!(never.hdr, HdrSetting::Never);
        assert_eq!(VdSettings::default().hdr_desktop_gamma, DesktopGamma::Gamma22);
        let srgb: VdSettings = toml::from_str("hdr_desktop_gamma = \"srgb\"").unwrap();
        assert_eq!(srgb.hdr_desktop_gamma, DesktopGamma::Srgb);
        assert!(toml::to_string(&VdSettings::default()).unwrap().contains("hdr_desktop_gamma = \"2.2\""));
        // Demande à l'agent : aller-retour par le fichier.
        let c = Created { luid_low: 4242, luid_high: -1, target: 3 };
        let req = hdr::HdrRequest {
            screens: vec![hdr::HdrAsk {
                created: c,
                on: true,
                apply: Some(hdr::ColorApply { profile: "C:\\x.icm".into(), sdr_white: 203.0, max: 1000.0, full_frame: Some(1000.0), replace: None }),
                restore: None,
                toggle: false,
                expect: None,
                wait_ms: Some(0),
            }],
        };
        assert_eq!(serde_json::from_slice::<hdr::HdrRequest>(&serde_json::to_vec(&req).unwrap()).unwrap(), req);
        // Valeurs de l'écran : absentes, par défaut ; bornées comme dans le cœur.
        let lum: hdr::ScreenLuminance = serde_json::from_str("{}").unwrap();
        assert_eq!(lum, hdr::ScreenLuminance { max: 1000.0, full_frame: 1000.0, min: 0.0, sdr_white: 203.0 });
        let wild = hdr::ScreenLuminance { max: 50_000.0, full_frame: 20_000.0, min: -1.0, sdr_white: f32::NAN }.bounded();
        assert_eq!(wild, hdr::ScreenLuminance { max: 10_000.0, full_frame: 10_000.0, min: 0.0, sdr_white: 203.0 });
        let dim = hdr::ScreenLuminance { max: 40.0, full_frame: 600.0, min: 3.0, sdr_white: 900.0 }.bounded();
        assert_eq!(dim, hdr::ScreenLuminance { max: 100.0, full_frame: 100.0, min: 1.0, sdr_white: 480.0 });
        let seen = hdr::HdrSeen {
            read: true,
            supported: true,
            active: true,
            luminance: Some(hdr::Luminance { min: 0.01, max: 1000.0, max_full_frame: 600.0 }),
            sdr_white: Some(240.0),
            method: Some("DISPLAYCONFIG_SET_HDR_STATE".into()),
            waited_ms: Some(180),
            ..hdr::HdrSeen::default()
        };
        assert_eq!(
            hdr::log_line("\\\\.\\DISPLAY9", true, &seen),
            "écran \\\\.\\DISPLAY9 : HDR demandé oui, obtenu oui, luminance donnée par Windows 0.010–1000 nits (pleine image 600 nits), blanc SDR 240 nits, capture en R16G16B16A16 flottant ; bascule par DISPLAYCONFIG_SET_HDR_STATE, confirmée en 180 ms"
        );
    }

    // --- Couleur des écrans en HDR (docs/hdr.md, « Réglage du HDR ») -------

    const XDR: hdr::ScreenLuminance = hdr::ScreenLuminance { max: 1600.0, full_frame: 1000.0, min: 0.005, sdr_white: 240.0 };

    fn ours(name: &Option<String>) -> bool {
        name.as_deref().is_some_and(|n| n.starts_with("KyberNow-HDR-0-"))
    }

    #[test]
    fn profil_et_blanc_poses_avec_le_hdr_puis_remis() {
        let (m, sim, _) = simulated(VdSettings::default());
        {
            let mut screen = sim.screen.lock().unwrap();
            screen.profiles[0] = Some("Mon écran.icm".into());
            screen.whites[0] = Some(300.0);
        }
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true]);
        let installed = {
            let screen = sim.screen.lock().unwrap();
            assert!(ours(&screen.profiles[0]), "notre profil, par défaut pour l'écran");
            assert_eq!(screen.whites[0], Some(240.0), "blanc du bureau de l'appareil");
            assert_eq!(screen.installed.len(), 1);
            screen.installed[0].clone()
        };
        // Le profil est écrit avant l'appel à l'agent, avec les valeurs de l'appareil.
        let bytes = std::fs::read(m.data_dir.join("display").join(&installed)).unwrap();
        assert_eq!(installed, icc::file_name(0, &bytes));
        assert_eq!(bytes, icc::profile(&XDR, true));
        // L'état d'avant est noté, pour une remise même après un plantage.
        let noted = hdr_file(&m).unwrap();
        let color = noted.screens[0].color.clone().unwrap();
        assert_eq!(color, hdr::ColorOriginal { installed: installed.clone(), profile: Some("Mon écran.icm".into()), sdr_white: Some(300.0), user: None });
        // Fin : profil retiré, profil et blanc d'avant remis, HDR remis.
        m.stop("fin du test");
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.profiles[0].as_deref(), Some("Mon écran.icm"));
        assert_eq!(screen.whites[0], Some(300.0));
        assert!(screen.installed.is_empty());
        assert!(!screen.hdr_memory[0]);
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn valeurs_changees_en_session_et_gamma_srgb() {
        let (m, sim, _) = simulated(VdSettings { hdr_desktop_gamma: DesktopGamma::Srgb, ..VdSettings::default() });
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        let first = sim.screen.lock().unwrap().profiles[0].clone().unwrap();
        // « sRGB de Windows » : le profil garde les luminosités, sa table ne change rien.
        let bytes = std::fs::read(m.data_dir.join("display").join(&first)).unwrap();
        assert_eq!(bytes, icc::profile(&hdr::ScreenLuminance::default(), false));
        // L'app donne les valeurs d'un autre écran : nouveau profil, l'ancien retiré, sans rebasculer le HDR.
        assert_eq!(m.set_session_hdr("tv", &[Some(XDR)]), Some(vec![true]));
        {
            let screen = sim.screen.lock().unwrap();
            assert_eq!(screen.installed.len(), 1);
            assert_ne!(screen.installed[0], first);
            assert!(screen.hdr_calls.last().unwrap().is_empty(), "HDR déjà en place");
        }
        // Mêmes valeurs : rien à faire.
        let calls = sim.screen.lock().unwrap().hdr_calls.len();
        assert_eq!(m.set_session_hdr("tv", &[Some(XDR)]), Some(vec![true]));
        assert_eq!(sim.screen.lock().unwrap().hdr_calls.len(), calls);
        // Retour en SDR : la couleur d'avant revient tout de suite.
        assert_eq!(m.set_session_hdr("tv", &[None]), Some(vec![false]));
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.profiles[0], None);
        assert!(screen.installed.is_empty());
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn couleur_remise_apres_un_plantage() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, trois_ecrans(), &[Some(XDR), None, Some(XDR)], None, Some("mac".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().installed.len(), 2);
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        let screen = sim.screen.lock().unwrap();
        assert!(screen.installed.is_empty());
        assert_eq!(screen.profiles, [None, None, None, None]);
        assert!(!again.hdr_path().exists());
    }

    #[test]
    fn couleur_remise_a_la_creation_suivante_si_l_ecran_a_disparu() {
        let (m, sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        let _ = sim.remove(slot_guid(0));
        let again = Manager::with_backend(m.data_dir.clone(), VdSettings::default(), Box::new(sim.clone()));
        again.recover();
        assert!(hdr_file(&again).unwrap().screens[0].color.is_some(), "rien à remettre tant que l'écran n'existe pas");
        assert!(ours(&sim.screen.lock().unwrap().profiles[0]), "Windows garde le profil de l'écran");
        // Session suivante en HDR : le profil d'avant reste celui d'avant notre premier passage.
        again.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &on(&[true]), None, Some("tv".into()), None).unwrap();
        assert_eq!(hdr_file(&again).unwrap().screens[0].color.as_ref().unwrap().profile, None);
        assert_eq!(sim.screen.lock().unwrap().installed.len(), 1, "l'ancien profil remplacé");
        again.stop("fin du test");
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.profiles[0], None);
        assert!(screen.installed.is_empty());
        assert!(!again.hdr_path().exists());
    }

    #[test]
    fn profil_refuse_le_hdr_reste() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().color_fails = true;
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true]);
        assert!(sim.screen.lock().unwrap().installed.is_empty());
        assert!(hdr_file(&m).unwrap().screens[0].color.is_none());
        m.stop("fin du test");
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn ecran_du_pret_en_hdr() {
        let (m, sim, _) = simulated(VdSettings::default());
        let started = m.start_keeping_others(TV, Some("pret-1".into()), Some(XDR)).unwrap();
        assert_eq!(started.hdr, vec![true]);
        assert!(ours(&sim.screen.lock().unwrap().profiles[0]));
        m.stop("fin du prêt");
        assert!(sim.screen.lock().unwrap().installed.is_empty());
        // Sans HDR demandé : comme avant.
        let started = m.start_keeping_others(TV, Some("pret-2".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false]);
    }

    #[test]
    fn verification_du_hdr_bonne_gardee_et_donnee() {
        let (m, _sim, _) = simulated(VdSettings::default());
        m.start_screens_hdr(Origin::App, trois_ecrans(), &[Some(XDR), None, Some(XDR)], None, Some("mac".into()), None).unwrap();
        let checks = m.status()["session"]["hdr_check"].clone();
        assert_eq!(checks[0]["status"], "ok");
        assert_eq!(checks[0]["seen"]["max"], 1600.0);
        assert_eq!(checks[0]["seen"]["max_full_frame"], 1600.0);
        assert_eq!(checks[0]["way"], "system");
        assert_eq!(checks[1], Value::Null, "écran en SDR : rien à vérifier");
        assert_eq!(checks[2]["status"], "ok");
        // Gardée dans hdr-session.json avec l'état d'origine.
        let noted = hdr_file(&m).unwrap();
        assert!(noted.screens.iter().all(|r| r.check.as_ref().is_some_and(|c| c.status == hdr::CheckStatus::Ok)));
        // Retour en SDR d'un écran : sa vérification part.
        m.set_session_hdr("mac", &[Some(XDR), None, None]).unwrap();
        assert_eq!(m.status()["session"]["hdr_check"][2], Value::Null);
        m.stop("fin du test");
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn verification_du_hdr_profil_pas_pris() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().desc_ignores_profile = true;
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true], "la stratégie ne change pas : le HDR reste");
        let check = &m.status()["session"]["hdr_check"][0];
        assert_eq!(check["status"], "profile");
        assert_eq!(check["seen"]["max"], 1000.0);
        assert_eq!(check["wanted"]["max"], 1600.0);
        assert_eq!(hdr_file(&m).unwrap().screens[0].check.as_ref().unwrap().status, hdr::CheckStatus::Profile);
        // Les trois voies essayées, aucune gardée.
        let ways: Vec<Value> = check["tries"].as_array().unwrap().iter().map(|t| t["way"].clone()).collect();
        assert_eq!(ways, vec![json!("system"), json!("user"), json!("toggle")]);
        assert_eq!(check["way"], Value::Null);
        assert_eq!(*m.hdr_way.lock().unwrap(), None);
        // Toujours en HDR après la coupure.
        assert!(sim.screen.lock().unwrap().hdr[0]);
    }

    #[test]
    fn voie_du_compte_de_l_utilisateur_gardee_puis_remise() {
        let (m, sim, _) = simulated(VdSettings::default());
        {
            let mut screen = sim.screen.lock().unwrap();
            screen.desc_needs = Some(hdr::Way::User);
            screen.user_profiles[0] = Some("Mon profil.icm".into());
        }
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        let check = m.status()["session"]["hdr_check"][0].clone();
        assert_eq!(check["status"], "ok");
        assert_eq!(check["way"], "user");
        assert_eq!(check["tries"].as_array().unwrap().len(), 2);
        assert_eq!(*m.hdr_way.lock().unwrap(), Some(hdr::Way::User));
        let user = hdr_file(&m).unwrap().screens[0].color.clone().unwrap().user.unwrap();
        assert_eq!(user.original.as_deref(), Some("Mon profil.icm"));
        assert_eq!(sim.screen.lock().unwrap().user_waits, vec![CHECK_WAIT_MS]);
        // Fin : profil retiré du compte aussi, le profil du compte d'avant remis.
        m.stop("fin du test");
        {
            let screen = sim.screen.lock().unwrap();
            assert!(screen.user_assoc.is_empty());
            assert_eq!(screen.user_profiles[0].as_deref(), Some("Mon profil.icm"));
            assert!(screen.installed.is_empty());
        }
        assert!(!m.hdr_path().exists());
        // Session suivante : la voie gardée, celle d'avant faite sans attendre.
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(m.status()["session"]["hdr_check"][0]["way"], "user");
        let screen = sim.screen.lock().unwrap();
        assert_eq!(screen.waits.last(), Some(&Some(0)));
        assert_eq!(screen.user_waits.last(), Some(&CHECK_WAIT_MS));
    }

    #[test]
    fn voie_hdr_coupe_puis_remis_et_capture_relancee() {
        let (m, sim, _) = simulated(VdSettings::default());
        {
            let mut screen = sim.screen.lock().unwrap();
            screen.desc_needs = Some(hdr::Way::Toggle);
            screen.user_fails = true;
        }
        let started = m.start_screens_hdr(Origin::App, trois_ecrans(), &[Some(XDR), None, Some(XDR)], None, Some("mac".into()), None).unwrap();
        assert_eq!(started.hdr, vec![true, false, true]);
        let check = m.status()["session"]["hdr_check"][2].clone();
        assert_eq!(check["status"], "ok");
        assert_eq!(check["way"], "toggle");
        assert!(check["tries"][1]["error"].as_str().unwrap().contains("aucun compte"), "{check}");
        assert_eq!(*m.hdr_way.lock().unwrap(), Some(hdr::Way::Toggle));
        // Nouvelles valeurs pour un écran secondaire : refait, sa capture WGC relancée.
        let wgc = |sim: &Simulated| sim.screen.lock().unwrap().steps.iter().filter(|s| **s == "wgc").count();
        let before = wgc(&sim);
        let other = hdr::ScreenLuminance { max: 1200.0, ..XDR };
        assert_eq!(m.set_session_hdr("mac", &[Some(XDR), None, Some(other)]), Some(vec![true, false, true]));
        assert_eq!(m.status()["session"]["hdr_check"][2]["status"], "ok");
        assert_eq!(m.status()["session"]["hdr_check"][2]["seen"]["max"], 1200.0);
        assert!(wgc(&sim) > before, "HDR coupé sur un écran secondaire : capture relancée");
    }

    #[test]
    fn compte_pas_encore_remis_l_etat_d_origine_reste_note() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().desc_needs = Some(hdr::Way::User);
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        sim.screen.lock().unwrap().user_restore_fails = true;
        m.stop("fin du test");
        assert!(hdr_file(&m).unwrap().screens[0].color.as_ref().is_some_and(|c| c.user.is_some()), "remise à refaire");
        assert_eq!(sim.screen.lock().unwrap().installed.len(), 1, "profil gardé tant que le compte n'est pas fait");
        // Session suivante, le compte répond : l'ancien profil est remplacé, puis tout est remis à la fin.
        sim.screen.lock().unwrap().user_restore_fails = false;
        m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(sim.screen.lock().unwrap().user_assoc.len(), 1, "un seul profil dans la portée du compte");
        m.stop("fin du test");
        let screen = sim.screen.lock().unwrap();
        assert!(screen.user_assoc.is_empty());
        assert_eq!(screen.user_profiles[0], None);
        assert!(screen.installed.is_empty());
        assert!(!m.hdr_path().exists());
    }

    #[test]
    fn verification_du_hdr_ecran_pas_en_hdr() {
        let (m, sim, _) = simulated(VdSettings::default());
        sim.screen.lock().unwrap().hdr_unsupported = vec![0];
        let started = m.start_screens_hdr(Origin::App, vec![Screen::single(TV)], &[Some(XDR)], None, Some("tv".into()), None).unwrap();
        assert_eq!(started.hdr, vec![false]);
        assert_eq!(m.status()["session"]["hdr_check"][0]["status"], "not_hdr");
    }

    #[test]
    fn verification_du_hdr_tolerance_et_blanc() {
        let lum = |max, max_full_frame| Some(hdr::Luminance { min: 0.0, max, max_full_frame });
        let seen = |l, w| hdr::HdrSeen { read: true, active: true, luminance: l, sdr_white: w, ..hdr::HdrSeen::default() };
        // 5 % près.
        assert_eq!(hdr::check(&XDR, &seen(lum(1560.0, 1040.0), Some(240.0))).status, hdr::CheckStatus::Ok);
        assert_eq!(hdr::check(&XDR, &seen(lum(1500.0, 1000.0), Some(240.0))).status, hdr::CheckStatus::Profile);
        assert_eq!(hdr::check(&XDR, &seen(lum(1600.0, 1600.0), Some(240.0))).status, hdr::CheckStatus::Ok, "plein écran noté, pas jugé");
        assert_eq!(hdr::check(&XDR, &seen(lum(1600.0, 1000.0), Some(80.0))).status, hdr::CheckStatus::White);
        assert_eq!(hdr::check(&XDR, &seen(lum(1600.0, 1000.0), None)).status, hdr::CheckStatus::Ok, "blanc illisible : pas jugé");
        assert_eq!(hdr::check(&XDR, &seen(None, Some(240.0))).status, hdr::CheckStatus::Unread);
        let line = hdr::check_line("\\\\.\\DISPLAY9", &hdr::check(&XDR, &seen(lum(1000.0, 600.0), Some(240.0))));
        assert!(line.contains("Windows n'a pas pris le profil : les jeux voient 1000 nits (plein écran 600"), "{line}");
        assert!(line.contains("au lieu de 1600 nits"), "{line}");
    }

    #[test]
    fn hdr_de_l_ecran_du_pc_garde_30_s() {
        let (m, sim, _) = simulated(VdSettings::default());
        assert!(!m.display_hdr_cached());
        sim.screen.lock().unwrap().physical_hdr = true;
        assert!(!m.display_hdr_cached(), "lu il y a moins de 30 s");
        let reads = |sim: &Simulated| sim.screen.lock().unwrap().steps.iter().filter(|s| **s == "pc").count();
        assert_eq!(reads(&sim), 1);
        *m.display_hdr_seen.lock().unwrap() = Some((Instant::now() - DISPLAY_HDR_CACHE, false));
        assert!(m.display_hdr_cached());
        assert_eq!(reads(&sim), 2);
    }
}
