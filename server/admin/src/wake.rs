//! Les cartes réseau de l'ordinateur pour le réveil par le réseau
//! (Wake-on-LAN) : `wake` de `GET /api/stream/info` (les apps les gardent pour
//! réveiller l'ordinateur une fois éteint) et de `GET /api/status` (ligne
//! « Réveil par le réseau » de la page Système).
//!
//! Seules les cartes physiques en service comptent : Ethernet d'abord, Wi-Fi
//! ensuite, jamais les cartes virtuelles (Hyper-V, WSL, VPN, machines
//! virtuelles), Bluetooth ni la boucle locale. Pour chacune : son adresse MAC,
//! son adresse IPv4, l'adresse de diffusion de son sous-réseau (d'après le
//! préfixe), sa sorte et `armed`, ce que Windows en permet (la carte est-elle
//! autorisée à réveiller l'ordinateur, `powercfg /devicequery wake_armed`).
//!
//! Un fil dédié relit les cartes toutes les minutes (`GetIfTable2` pour les
//! cartes et leur nature, `GetAdaptersAddresses` pour leurs adresses) et
//! `powercfg` toutes les 5 minutes ; `info` et `status` ne lisent que la
//! mémoire (les apps demandent `info` toutes les 8 s). Hors Windows
//! (développement), une carte Ethernet simulée, à l'adresse du Mac ; Station
//! Mac et Station Linux (`linux_net.rs`) : leurs vraies cartes.

// Hors Windows, la lecture des réponses de Windows n'est que testée.
#![cfg_attr(not(windows), allow(dead_code))]

use std::net::Ipv4Addr;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;

/// Cartes relues ce délai après la lecture précédente.
const CARDS_EVERY: Duration = Duration::from_secs(60);
/// Autorisations de réveil relues ce délai après la lecture précédente
/// (`powercfg` est un programme à lancer).
const ARMED_EVERY: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    // Dans l'ordre où les apps les essaient.
    Ethernet,
    Wifi,
}

/// Une carte telle que les apps la gardent (`kybernow_core::wake::WakeTarget`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Card {
    /// `AA:BB:CC:DD:EE:FF` : l'adresse **en service**, celle que voit le réseau.
    /// Wi-Fi à adresse privée (Mac), aléatoire (Windows) ou clonée (Linux) : ce
    /// n'est pas celle d'usine, et elle change avec le temps.
    pub mac: String,
    /// L'adresse d'usine, si c'en est une autre ([`for_apps`]).
    #[serde(skip)]
    pub factory: Option<String>,
    pub ipv4: Option<String>,
    /// Adresse de diffusion du sous-réseau de `ipv4`.
    pub broadcast: Option<String>,
    pub kind: Kind,
    /// Windows permet à la carte de réveiller l'ordinateur ; `None` : inconnu.
    pub armed: Option<bool>,
    /// Nom de la carte (« Intel(R) Ethernet Connection I219-V »).
    pub name: String,
    /// Vitesse de la prise en Mbit/s (`TransmitLinkSpeed` de Windows ; en
    /// Wi-Fi, le débit annoncé par la borne) ; `None` : inconnue. Pas
    /// envoyée aux apps : elle sert au « Débit maximal » de PyroWave en Auto
    /// ([`link`], `pyrowave.rs`).
    #[serde(skip)]
    pub link_mbps: Option<u32>,
}

static CARDS: Mutex<Vec<Card>> = Mutex::new(Vec::new());

/// Les cartes, telles que relues en dernier (vide avant la première lecture).
pub fn cards() -> Vec<Card> {
    CARDS.lock().unwrap().clone()
}

/// Ce que gardent les apps : chaque carte par son adresse en service, puis par
/// celle d'usine. Éteint plutôt qu'en veille, un ordinateur peut revenir à la
/// seconde ; envoyer aux deux ne gêne pas.
pub fn for_apps(cards: Vec<Card>) -> Vec<Card> {
    let mut out = cards.clone();
    for c in cards {
        if let Some(mac) = c.factory.clone().filter(|m| !out.iter().any(|o| o.mac == *m)) {
            out.push(Card { mac, factory: None, ..c });
        }
    }
    out
}

/// La prise réseau de la Station, pour le « Débit maximal » de PyroWave en
/// Auto : sa sorte et sa vitesse (Mbit/s), celles de la première carte avec
/// une adresse et une vitesse connue, dans l'ordre de [`cards`] (Ethernet,
/// carte de la passerelle d'abord) ; `None` : inconnue.
pub fn link() -> Option<(Kind, u32)> {
    link_of(&cards())
}

fn link_of(cards: &[Card]) -> Option<(Kind, u32)> {
    cards.iter().filter(|c| c.ipv4.is_some()).find_map(|c| c.link_mbps.map(|m| (c.kind, m)))
}

/// Lance la relecture de fond (au démarrage d'Admin).
pub fn start() {
    let spawned = std::thread::Builder::new().name("cartes-reseau".into()).spawn(|| {
        let mut armed: Option<Vec<String>> = None;
        let mut armed_at: Option<std::time::Instant> = None;
        loop {
            if armed_at.is_none_or(|t| t.elapsed() >= ARMED_EVERY) {
                armed = platform::armed();
                armed_at = Some(std::time::Instant::now());
            }
            let cards = platform::cards(armed.as_deref());
            let mut current = CARDS.lock().unwrap();
            if *current != cards {
                let list: Vec<String> = cards
                    .iter()
                    .map(|c| format!("{}{} {}{}", if c.name.is_empty() { String::new() } else { format!("{} ", c.name) }, c.mac, c.ipv4.as_deref().unwrap_or("sans IPv4"), match c.armed {
                        Some(true) => ", réveil permis",
                        Some(false) => ", réveil non permis",
                        None => "",
                    }))
                    .collect();
                tracing::info!("cartes réseau pour le réveil : {}", if list.is_empty() { "aucune".to_string() } else { list.join(" ; ") });
                *current = cards;
            }
            drop(current);
            std::thread::sleep(CARDS_EVERY);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("cartes réseau : relecture impossible ({e})");
    }
}

/// Adresse de diffusion de `ip/prefix` (192.168.1.20/24 → 192.168.1.255).
pub fn broadcast(ip: Ipv4Addr, prefix: u8) -> Ipv4Addr {
    let host_bits = 32 - u32::from(prefix.min(32));
    let mask = if host_bits == 32 { 0 } else { u32::MAX << host_bits };
    Ipv4Addr::from(u32::from(ip) | !mask)
}

fn format_mac(mac: &[u8]) -> String {
    mac.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Une interface réseau telle que Windows la décrit.
#[derive(Debug, Clone, Default)]
struct Adapter {
    /// Identifiant de l'interface (LUID), pour rattacher ses adresses.
    luid: u64,
    /// Description de la carte (celle du Gestionnaire de périphériques).
    name: String,
    /// `PhysicalAddress` : l'adresse en service.
    mac: Vec<u8>,
    /// `PermanentPhysicalAddress` : celle d'usine.
    factory: Vec<u8>,
    /// `IF_TYPE_*` : 6 Ethernet, 71 Wi-Fi.
    if_type: u32,
    /// `NDIS_PHYSICAL_MEDIUM` ; `None` : inconnu.
    medium: Option<i32>,
    /// Un connecteur physique (`ConnectorPresent`, comme
    /// `Get-NetAdapter -Physical`) ; `None` : inconnu.
    connector: Option<bool>,
    /// Interface de filtre posée sur une carte (QoS, WFP…).
    filter: bool,
    up: bool,
    /// Adresses IPv4 et longueur de leur préfixe.
    ipv4: Vec<(Ipv4Addr, u8)>,
    /// Une passerelle par défaut : la carte du réseau local.
    gateway: bool,
    /// Son adresse IPv4.
    router: Option<Ipv4Addr>,
    /// Vitesse de la prise en bit/s (`TransmitLinkSpeed`) ; 0 : inconnue.
    speed_bps: u64,
}

const IF_TYPE_ETHERNET: u32 = 6;
const IF_TYPE_WIFI: u32 = 71;
const MEDIUM_WIRELESS_LAN: i32 = 1;
const MEDIUM_NATIVE_802_11: i32 = 9;
const MEDIUM_BLUETOOTH: i32 = 10;

/// Mots des cartes virtuelles que Windows décrit parfois comme physiques.
const VIRTUAL_NAMES: [&str; 16] = [
    "virtual", "hyper-v", "vethernet", "wsl", "vpn", "tap-", "wintun", "wireguard", "tailscale", "zerotier", "vmware",
    "virtualbox", "bluetooth", "loopback", "npcap", "rndis",
];

fn mac6(bytes: &[u8]) -> Option<[u8; 6]> {
    let mac: [u8; 6] = bytes.try_into().ok()?;
    // Ni adresse nulle ni adresse de groupe.
    (mac != [0; 6] && mac[0] & 1 == 0).then_some(mac)
}

impl Adapter {
    fn mac6(&self) -> Option<[u8; 6]> {
        mac6(&self.mac)
    }

    fn kind(&self) -> Option<Kind> {
        match (self.if_type, self.medium) {
            (_, Some(MEDIUM_BLUETOOTH)) => None,
            (IF_TYPE_WIFI, _) | (IF_TYPE_ETHERNET, Some(MEDIUM_NATIVE_802_11 | MEDIUM_WIRELESS_LAN)) => Some(Kind::Wifi),
            (IF_TYPE_ETHERNET, _) => Some(Kind::Ethernet),
            _ => None,
        }
    }

    /// Carte physique en service, Ethernet ou Wi-Fi.
    fn usable(&self) -> bool {
        let name = self.name.to_lowercase();
        self.up
            && !self.filter
            && self.connector != Some(false)
            && self.kind().is_some()
            && self.mac6().is_some()
            && !VIRTUAL_NAMES.iter().any(|w| name.contains(w))
    }

    /// Première adresse IPv4 utilisable (pas celles que Windows se donne
    /// faute de réseau, 169.254.x.x).
    fn address(&self) -> Option<(Ipv4Addr, u8)> {
        self.ipv4.iter().copied().find(|(a, _)| !a.is_link_local() && !a.is_loopback() && !a.is_unspecified())
    }
}

/// Lettres et chiffres d'un nom de périphérique, en minuscules : `powercfg`
/// écrit dans la page de code de la console, qui abîme les lettres hors ASCII
/// (« ® »), et compare ainsi un nom à lui-même.
fn normalized(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// Périphériques de la sortie de `powercfg /devicequery wake_armed`, un par
/// ligne (« NONE », ou sa traduction, quand il n'y en a aucun : il ne
/// ressemble à aucune carte).
fn parse_armed(output: &str) -> Vec<String> {
    output.lines().map(normalized).filter(|l| !l.is_empty()).collect()
}

/// Les cartes à donner aux apps, dans l'ordre où les essayer : Ethernet avant
/// Wi-Fi, la carte de la passerelle par défaut d'abord, une adresse MAC une
/// seule fois. `armed` : les périphériques autorisés à réveiller l'ordinateur
/// (`None` : inconnu).
fn select(adapters: &[Adapter], armed: Option<&[String]>) -> Vec<Card> {
    let mut usable: Vec<&Adapter> = adapters.iter().filter(|a| a.usable()).collect();
    // Une carte reliée à un commutateur virtuel (Hyper-V, externe) n'a pas
    // d'adresse : la carte virtuelle de l'ordinateur, qui porte la même adresse
    // MAC, a la sienne.
    let address = |a: &Adapter| {
        a.address().or_else(|| adapters.iter().filter(|o| o.mac == a.mac && o.up).find_map(Adapter::address))
    };
    let gateway = |a: &Adapter| a.gateway || adapters.iter().any(|o| o.mac == a.mac && o.up && o.gateway);
    usable.sort_by_key(|a| (a.kind(), !gateway(a), address(a).is_none()));
    let mut cards: Vec<Card> = Vec::new();
    for a in usable {
        let (Some(mac), Some(kind)) = (a.mac6(), a.kind()) else { continue };
        let mac = format_mac(&mac);
        if cards.iter().any(|c| c.mac == mac) {
            continue;
        }
        let ip = address(a);
        let name = a.name.trim().to_string();
        cards.push(Card {
            factory: mac6(&a.factory).map(|m| format_mac(&m)).filter(|m| *m != mac),
            mac,
            ipv4: ip.map(|(ip, _)| ip.to_string()),
            broadcast: ip.map(|(ip, prefix)| broadcast(ip, prefix).to_string()),
            kind,
            armed: armed.map(|list| list.contains(&normalized(&name))),
            name,
            // Une carte sur un commutateur virtuel : la vitesse de la carte physique.
            link_mbps: Some(a.speed_bps)
                .filter(|s| *s > 0 && *s != u64::MAX)
                .or_else(|| adapters.iter().filter(|o| o.mac == a.mac && o.up).map(|o| o.speed_bps).find(|s| *s > 0 && *s != u64::MAX))
                .map(|s| (s / 1_000_000).min(u64::from(u32::MAX)) as u32),
        });
    }
    cards
}

#[cfg(windows)]
mod platform {
    use std::net::Ipv4Addr;
    use std::os::windows::process::CommandExt;

    use windows_sys::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR};
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_FRIENDLY_NAME,
        GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, GetIfTable2, IP_ADAPTER_ADDRESSES_LH, MIB_IF_TABLE2,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    use super::{Adapter, Card, parse_armed, select};

    use crate::proc::CREATE_NO_WINDOW;

    pub fn cards(armed: Option<&[String]>) -> Vec<Card> {
        let mut adapters = interfaces();
        attach_addresses(&mut adapters);
        select(&adapters, armed)
    }

    /// Les périphériques autorisés à réveiller l'ordinateur ; `None` si
    /// `powercfg` ne répond pas.
    pub fn armed() -> Option<Vec<String>> {
        let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
        let out = std::process::Command::new(root.join("System32").join("powercfg.exe"))
            .args(["/devicequery", "wake_armed"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match out {
            Ok(o) if o.status.success() => Some(parse_armed(&String::from_utf8_lossy(&o.stdout))),
            Ok(o) => {
                tracing::info!("powercfg /devicequery wake_armed : {}", o.status);
                None
            }
            Err(e) => {
                tracing::info!("powercfg introuvable : {e}");
                None
            }
        }
    }

    fn wide(s: &[u16]) -> String {
        let len = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        String::from_utf16_lossy(&s[..len])
    }

    /// Toutes les interfaces, cartes reliées à un commutateur virtuel comprises
    /// (`GetAdaptersAddresses` ne les voit pas : elles n'ont pas de pile IP).
    fn interfaces() -> Vec<Adapter> {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if unsafe { GetIfTable2(&mut table) } != NO_ERROR || table.is_null() {
            return Vec::new();
        }
        let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
        let adapters = rows
            .iter()
            .map(|r| {
                let flags = r.InterfaceAndOperStatusFlags._bitfield;
                let len = (r.PhysicalAddressLength as usize).min(r.PhysicalAddress.len());
                Adapter {
                    luid: unsafe { r.InterfaceLuid.Value },
                    name: wide(&r.Description),
                    mac: r.PhysicalAddress[..len].to_vec(),
                    factory: r.PermanentPhysicalAddress[..len].to_vec(),
                    if_type: r.Type,
                    medium: Some(r.PhysicalMediumType),
                    // HardwareInterface : bit 0, FilterInterface : bit 1, ConnectorPresent : bit 2.
                    connector: Some(flags & 0b100 != 0),
                    filter: flags & 0b10 != 0,
                    up: r.OperStatus == IfOperStatusUp,
                    speed_bps: r.TransmitLinkSpeed,
                    ..Adapter::default()
                }
            })
            .collect();
        unsafe { FreeMibTable(table as *const _) };
        adapters
    }

    /// Les adresses IPv4 (et leur préfixe) et la passerelle de chaque carte.
    pub(super) fn attach_addresses(adapters: &mut Vec<Adapter>) {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER | GAA_FLAG_SKIP_FRIENDLY_NAME | GAA_FLAG_INCLUDE_GATEWAYS;
        // Tampon aligné pour IP_ADAPTER_ADDRESSES_LH ; agrandi si Windows le demande.
        let mut size: u32 = 16 * 1024;
        let mut buf: Vec<u64> = Vec::new();
        let mut status = ERROR_BUFFER_OVERFLOW;
        for _ in 0..3 {
            buf = vec![0u64; (size as usize).div_ceil(8)];
            status = unsafe { GetAdaptersAddresses(u32::from(AF_INET), flags, std::ptr::null(), buf.as_mut_ptr().cast(), &mut size) };
            if status != ERROR_BUFFER_OVERFLOW {
                break;
            }
        }
        if status != NO_ERROR {
            return;
        }
        let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = unsafe { &*p };
            let mut ipv4 = Vec::new();
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let addr = unsafe { &*u };
                let sa = addr.Address.lpSockaddr;
                if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                    let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                    let ip = Ipv4Addr::from(u32::from_be(unsafe { sin.sin_addr.S_un.S_addr }));
                    ipv4.push((ip, addr.OnLinkPrefixLength));
                }
                u = addr.Next;
            }
            let luid = unsafe { a.Luid.Value };
            let gateway = !a.FirstGatewayAddress.is_null();
            let mut router = None;
            let mut g = a.FirstGatewayAddress;
            while !g.is_null() && router.is_none() {
                let sa = unsafe { (*g).Address.lpSockaddr };
                if !sa.is_null() && unsafe { (*sa).sa_family } == AF_INET {
                    let sin = unsafe { &*(sa as *const SOCKADDR_IN) };
                    router = Some(Ipv4Addr::from(u32::from_be(unsafe { sin.sin_addr.S_un.S_addr })));
                }
                g = unsafe { (*g).Next };
            }
            match adapters.iter_mut().find(|x| x.luid == luid) {
                Some(x) => {
                    x.ipv4 = ipv4;
                    x.gateway = gateway;
                    x.router = router;
                }
                // Absente de GetIfTable2 (ne devrait pas arriver) : prise telle quelle.
                None => {
                    let len = (a.PhysicalAddressLength as usize).min(a.PhysicalAddress.len());
                    let name = if a.Description.is_null() {
                        String::new()
                    } else {
                        unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(a.Description, (0..).take_while(|&i| *a.Description.add(i) != 0).count())) }
                    };
                    adapters.push(Adapter {
                        luid,
                        name,
                        mac: a.PhysicalAddress[..len].to_vec(),
                        if_type: a.IfType,
                        up: a.OperStatus == IfOperStatusUp,
                        ipv4,
                        gateway,
                        router,
                        ..Adapter::default()
                    });
                }
            }
            p = a.Next;
        }
    }
}

/// Chaque adresse IPv4 de cet ordinateur, avec son préfixe et son routeur (`lan.rs`).
#[cfg(all(windows, not(test)))]
pub fn routers() -> Vec<(Ipv4Addr, u8, Ipv4Addr)> {
    let mut adapters = Vec::new();
    platform::attach_addresses(&mut adapters);
    adapters.iter().filter_map(|a| a.address().zip(a.router).map(|((ip, prefix), router)| (ip, prefix, router))).collect()
}

/// Hors Windows : sur une Station Mac, ses vraies cartes (`mac` ci-dessous),
/// sur une Station Linux les siennes (`linux_net.rs`, `ethtool`) ;
/// sinon (Mac de développement) une carte Ethernet simulée, à l'adresse de
/// l'ordinateur, que Windows laisserait réveiller l'ordinateur.
#[cfg(not(windows))]
mod platform {
    use std::net::Ipv4Addr;

    use super::{Card, Kind, broadcast};

    /// Adresse administrée localement : aucune carte ne la porte.
    const SIMULATED_MAC: &str = "02:4B:4E:00:00:01";

    pub fn cards(_armed: Option<&[String]>) -> Vec<Card> {
        #[cfg(target_os = "macos")]
        if crate::mac::is_station() {
            return super::mac::cards();
        }
        #[cfg(target_os = "linux")]
        if crate::linux::is_station() {
            return crate::linux_net::cards();
        }
        let ip = crate::tls::lan_ip().and_then(|a| a.parse::<Ipv4Addr>().ok());
        vec![Card {
            mac: SIMULATED_MAC.into(),
            factory: None,
            ipv4: ip.map(|a| a.to_string()),
            broadcast: ip.map(|a| broadcast(a, 24).to_string()),
            kind: Kind::Ethernet,
            armed: Some(true),
            name: String::new(),
            link_mbps: None,
        }]
    }

    pub fn armed() -> Option<Vec<String>> {
        None
    }
}

/// Station Mac : les ports matériels de `networksetup` (qui en donne l'adresse
/// d'usine), ceux qui ont une adresse IPv4 (`ifconfig`, qui en donne l'adresse en
/// service : en Wi-Fi, l'adresse privée que macOS se choisit), la carte de la route par défaut en tête. Le réveil suit
/// « Réveil pour l'accès au réseau » (`pmset -g`, `womp`), pour toutes les cartes.
#[cfg(target_os = "macos")]
mod mac {
    use std::net::Ipv4Addr;
    use std::process::Command;

    use super::{Card, Kind, broadcast};

    fn run(program: &str, args: &[&str]) -> String {
        Command::new(program)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    }

    /// (port, interface, adresse matérielle) de `networksetup -listallhardwareports`.
    pub(super) fn ports(text: &str) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        let (mut port, mut device) = (None, None);
        for line in text.lines() {
            if let Some(p) = line.strip_prefix("Hardware Port: ") {
                port = Some(p.trim().to_string());
            } else if let Some(d) = line.strip_prefix("Device: ") {
                device = Some(d.trim().to_string());
            } else if let Some(m) = line.strip_prefix("Ethernet Address: ")
                && let (Some(p), Some(d)) = (port.take(), device.take())
            {
                let mac = m.trim().to_ascii_uppercase();
                if mac.len() == 17 {
                    out.push((p, d, mac));
                }
            }
        }
        out
    }

    /// Adresse IPv4 et diffusion d'une interface active (`ifconfig <if>`).
    pub(super) fn ipv4(text: &str) -> Option<(Ipv4Addr, Ipv4Addr)> {
        if text.contains("status: inactive") {
            return None;
        }
        let line = text.lines().map(str::trim).find(|l| l.starts_with("inet "))?;
        let words: Vec<&str> = line.split_whitespace().collect();
        let ip: Ipv4Addr = words.get(1)?.parse().ok()?;
        let after = |key: &str| words.iter().position(|w| *w == key).and_then(|i| words.get(i + 1));
        let bcast = match after("broadcast").and_then(|b| b.parse().ok()) {
            Some(b) => b,
            None => {
                let mask = u32::from_str_radix(after("netmask")?.trim_start_matches("0x"), 16).ok()?;
                broadcast(ip, mask.count_ones() as u8)
            }
        };
        (!ip.is_link_local() && !ip.is_loopback()).then_some((ip, bcast))
    }

    /// L'adresse matérielle en service (`ether` d'`ifconfig <if>`).
    pub(super) fn ether(text: &str) -> Option<String> {
        let mac = text.lines().find_map(|l| l.trim().strip_prefix("ether "))?.trim().to_ascii_uppercase();
        (mac.len() == 17).then_some(mac)
    }

    fn kind_of(port: &str) -> Option<Kind> {
        let p = port.to_ascii_lowercase();
        if p.contains("wi-fi") || p.contains("airport") {
            Some(Kind::Wifi)
        } else if p.contains("bluetooth") || p.contains("bridge") || p.contains("iphone") || p.contains("vpn") {
            None
        } else {
            Some(Kind::Ethernet)
        }
    }

    pub fn cards() -> Vec<Card> {
        let womp = run("/usr/bin/pmset", &["-g"]).lines().find_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("womp")).then(|| w.next() == Some("1"))
        });
        let default_if = run("/sbin/route", &["-n", "get", "default"])
            .lines()
            .find_map(|l| l.trim().strip_prefix("interface: ").map(str::to_string));
        let mut cards: Vec<(bool, (String, Card))> = ports(&run("/usr/sbin/networksetup", &["-listallhardwareports"]))
            .into_iter()
            .filter_map(|(port, device, factory)| {
                let kind = kind_of(&port)?;
                let text = run("/sbin/ifconfig", &[&device]);
                let (ip, bcast) = ipv4(&text)?;
                let mac = ether(&text).unwrap_or_else(|| factory.clone());
                let card = Card {
                    factory: (factory != mac).then_some(factory),
                    mac,
                    ipv4: Some(ip.to_string()),
                    broadcast: Some(bcast.to_string()),
                    kind,
                    armed: womp,
                    name: port,
                    // PyroWave en Auto (`pyrowave.rs`) : vitesse négociée de
                    // l'Ethernet ; le Wi-Fi plus bas, s'il est la prise retenue.
                    link_mbps: if kind == Kind::Ethernet { ethernet_mbps(&text) } else { None },
                };
                Some((default_if.as_deref() == Some(device.as_str()), (device, card)))
            })
            .collect();
        // La carte de la route par défaut, puis l'Ethernet, puis le Wi-Fi.
        cards.sort_by_key(|(default, (_, c))| (!default, c.kind));
        if let Some((_, (device, card))) = cards.first_mut()
            && card.kind == Kind::Wifi
        {
            card.link_mbps = wifi_mbps(device);
        }
        cards.into_iter().map(|(_, (_, c))| c).collect()
    }

    /// Vitesse négociée d'une prise Ethernet, d'après la ligne `media` de
    /// `ifconfig` (« autoselect (2500Base-T <full-duplex>) » → 2500,
    /// « 10GBase-T » → 10000) ; `None` : pas de lien ou inconnue.
    pub(super) fn ethernet_mbps(text: &str) -> Option<u32> {
        let line = text.lines().map(str::trim).find(|l| l.starts_with("media:"))?;
        let token = line.split('(').nth(1)?.split([' ', ')', '<']).next()?.to_ascii_lowercase();
        let speed = &token[..token.find("base")?];
        match speed.strip_suffix('g') {
            Some(g) => g.parse::<u32>().ok().map(|g| g * 1000),
            None => speed.parse().ok(),
        }
        .filter(|m| *m > 0)
    }

    /// Débit radio du Wi-Fi `device` (`spairport_network_rate` de
    /// `system_profiler SPAirPortDataType -json`, comme le débit annoncé par
    /// la borne sous Windows). `system_profiler` met plusieurs secondes :
    /// relu au plus toutes les 5 minutes.
    fn wifi_mbps(device: &str) -> Option<u32> {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        static CACHE: Mutex<Option<(Instant, String, Option<u32>)>> = Mutex::new(None);
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, dev, rate)) = cache.as_ref()
            && dev == device
            && at.elapsed() < Duration::from_secs(300)
        {
            return *rate;
        }
        let rate = wifi_rate(&run("/usr/sbin/system_profiler", &["SPAirPortDataType", "-json"]), device);
        *cache = Some((Instant::now(), device.to_string(), rate));
        rate
    }

    pub(super) fn wifi_rate(json: &str, device: &str) -> Option<u32> {
        let v: serde_json::Value = serde_json::from_str(json).ok()?;
        v["SPAirPortDataType"].as_array()?.iter().find_map(|x| {
            x["spairport_airport_interfaces"].as_array()?.iter().find_map(|i| {
                (i["_name"].as_str() == Some(device))
                    .then(|| i["spairport_current_network_information"]["spairport_network_rate"].as_u64())
                    .flatten()
                    .and_then(|r| u32::try_from(r).ok())
                    .filter(|r| *r > 0)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(name: &str, mac: [u8; 6], if_type: u32, medium: i32, ip: Option<(&str, u8)>) -> Adapter {
        Adapter {
            luid: u64::from(mac[5]),
            name: name.into(),
            mac: mac.to_vec(),
            factory: mac.to_vec(),
            if_type,
            medium: Some(medium),
            connector: Some(true),
            filter: false,
            up: true,
            ipv4: ip.map(|(a, p)| vec![(a.parse().unwrap(), p)]).unwrap_or_default(),
            gateway: ip.is_some(),
            router: None,
            speed_bps: 0,
        }
    }

    const ETH: [u8; 6] = [0x3C, 0x7C, 0x3F, 0x12, 0xAB, 0xCD];
    const WIFI: [u8; 6] = [0xA4, 0xB1, 0xC1, 0x00, 0x11, 0x22];

    #[test]
    fn vitesse_de_la_prise_pour_pyrowave() {
        let mut eth = adapter("Intel(R) Ethernet Connection (7) I219-V", ETH, 6, 14, Some(("192.168.1.20", 24)));
        eth.speed_bps = 1_000_000_000;
        let mut wifi = adapter("Intel(R) Wi-Fi 6 AX201 160MHz", WIFI, 71, 9, Some(("192.168.1.21", 24)));
        wifi.speed_bps = 1_201_000_000;
        let cards = select(&[wifi.clone(), eth.clone()], None);
        assert_eq!(cards[0].link_mbps, Some(1000));
        assert_eq!(link_of(&cards), Some((Kind::Ethernet, 1000)));
        // Ethernet débranché (sans adresse) : la prise est le Wi-Fi.
        eth.ipv4.clear();
        eth.gateway = false;
        assert_eq!(link_of(&select(&[wifi.clone(), eth], None)), Some((Kind::Wifi, 1201)));
        // Vitesse inconnue (0, ou u64::MAX que Windows donne parfois).
        wifi.speed_bps = u64::MAX;
        assert_eq!(link_of(&select(&[wifi], None)), None);
        // Pas dans le JSON des apps.
        assert!(serde_json::to_value(&cards[0]).unwrap().get("link_mbps").is_none());
    }

    #[test]
    fn diffusion_du_sous_reseau() {
        assert_eq!(broadcast("192.168.1.20".parse().unwrap(), 24), Ipv4Addr::new(192, 168, 1, 255));
        assert_eq!(broadcast("10.0.37.4".parse().unwrap(), 16), Ipv4Addr::new(10, 0, 255, 255));
        assert_eq!(broadcast("172.16.5.9".parse().unwrap(), 20), Ipv4Addr::new(172, 16, 15, 255));
        assert_eq!(broadcast("192.168.1.20".parse().unwrap(), 32), Ipv4Addr::new(192, 168, 1, 20));
        assert_eq!(broadcast("192.168.1.20".parse().unwrap(), 0), Ipv4Addr::BROADCAST);
    }

    #[test]
    fn ethernet_puis_wifi_sans_cartes_virtuelles() {
        let mut hyperv = adapter("Hyper-V Virtual Ethernet Adapter", [0x00, 0x15, 0x5D, 0x01, 0x02, 0x03], 6, 0, Some(("172.24.80.1", 20)));
        hyperv.connector = Some(false);
        let mut filter = adapter("Intel(R) Ethernet Connection (7) I219-V-WFP Native MAC Layer LightWeight Filter-0000", ETH, 6, 14, None);
        filter.filter = true;
        let mut down = adapter("Realtek PCIe 2.5GbE Family Controller", [0x10, 0x20, 0x30, 0x40, 0x50, 0x60], 6, 14, None);
        down.up = false;
        let adapters = vec![
            adapter("Intel(R) Wi-Fi 6 AX201 160MHz", WIFI, 71, 9, Some(("192.168.1.21", 24))),
            hyperv,
            adapter("Bluetooth Device (Personal Area Network)", [0xA4, 0xB1, 0xC1, 0x00, 0x11, 0x26], 6, 10, None),
            adapter("TAP-Windows Adapter V9", [0x00, 0xFF, 0x11, 0x22, 0x33, 0x44], 6, 0, Some(("10.8.0.2", 24))),
            adapter("Software Loopback Interface 1", [0; 6], 24, 0, Some(("127.0.0.1", 8))),
            filter,
            down,
            adapter("Intel(R) Ethernet Connection (7) I219-V", ETH, 6, 14, Some(("192.168.1.20", 24))),
        ];
        let armed = parse_armed("HID Keyboard Device\r\nIntel(R) Ethernet Connection (7) I219-V\r\nHID-compliant mouse\r\n");
        let cards = select(&adapters, Some(&armed));
        assert_eq!(
            cards,
            vec![
                Card {
                    mac: "3C:7C:3F:12:AB:CD".into(),
                    factory: None,
                    ipv4: Some("192.168.1.20".into()),
                    broadcast: Some("192.168.1.255".into()),
                    kind: Kind::Ethernet,
                    armed: Some(true),
                    name: "Intel(R) Ethernet Connection (7) I219-V".into(),
                    link_mbps: None,
                },
                Card {
                    mac: "A4:B1:C1:00:11:22".into(),
                    factory: None,
                    ipv4: Some("192.168.1.21".into()),
                    broadcast: Some("192.168.1.255".into()),
                    kind: Kind::Wifi,
                    armed: Some(false),
                    name: "Intel(R) Wi-Fi 6 AX201 160MHz".into(),
                    link_mbps: None,
                },
            ]
        );
        // `powercfg` muet : autorisation inconnue.
        assert!(select(&adapters, None).iter().all(|c| c.armed.is_none()));
        // Le JSON des apps.
        assert_eq!(
            serde_json::to_value(&cards[1]).unwrap(),
            serde_json::json!({ "mac": "A4:B1:C1:00:11:22", "ipv4": "192.168.1.21", "broadcast": "192.168.1.255", "kind": "wifi", "armed": false, "name": "Intel(R) Wi-Fi 6 AX201 160MHz" })
        );
    }

    /// « Adresses matérielles aléatoires » : l'adresse en service d'abord ;
    /// celle d'usine en plus, pour les apps seulement.
    #[test]
    fn l_adresse_en_service() {
        let mut wifi = adapter("Intel(R) Wi-Fi 6E AX210 160MHz", [0x32, 0x6E, 0x28, 0x82, 0x90, 0xD7], IF_TYPE_WIFI, MEDIUM_NATIVE_802_11, Some(("192.168.1.21", 24)));
        wifi.factory = vec![0xA4, 0xB1, 0xC1, 0x00, 0x11, 0x22];
        let cards = select(&[wifi.clone()], None);
        assert_eq!((cards.len(), cards[0].mac.as_str()), (1, "32:6E:28:82:90:D7"));
        let sent: Vec<_> = for_apps(cards).into_iter().map(|c| (c.mac, c.ipv4)).collect();
        let ip = Some("192.168.1.21".to_string());
        assert_eq!(sent, [("32:6E:28:82:90:D7".to_string(), ip.clone()), ("A4:B1:C1:00:11:22".to_string(), ip)]);
        // La même : une fois.
        wifi.factory = wifi.mac.clone();
        assert_eq!(for_apps(select(&[wifi], None)).len(), 1);
    }

    #[test]
    fn carte_reliee_a_un_commutateur_virtuel() {
        // La carte physique sans adresse, la carte virtuelle de l'ordinateur avec
        // la même adresse MAC et l'adresse du réseau local.
        let mut vswitch = adapter("Hyper-V Virtual Ethernet Adapter #2", ETH, 6, 0, Some(("192.168.1.20", 24)));
        vswitch.connector = Some(false);
        let physical = adapter("Intel(R) Ethernet Connection (7) I219-V", ETH, 6, 14, None);
        let cards = select(&[vswitch, physical], None);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].name, "Intel(R) Ethernet Connection (7) I219-V");
        assert_eq!((cards[0].ipv4.as_deref(), cards[0].broadcast.as_deref()), (Some("192.168.1.20"), Some("192.168.1.255")));
    }

    #[test]
    fn adresse_que_windows_se_donne_ecartee() {
        // 169.254.x.x : pas de réseau sur cette carte (câble branché sur rien).
        let lonely = adapter("Killer E2600 Gigabit Ethernet Controller", ETH, 6, 14, Some(("169.254.12.7", 16)));
        let cards = select(&[lonely], Some(&[]));
        assert_eq!((cards[0].ipv4.as_ref(), cards[0].broadcast.as_ref(), cards[0].armed), (None, None, Some(false)));
    }

    #[test]
    fn la_carte_de_la_passerelle_d_abord() {
        let mut second = adapter("Realtek PCIe 2.5GbE Family Controller", [0x10, 0x20, 0x30, 0x40, 0x50, 0x60], 6, 14, Some(("10.0.0.5", 24)));
        second.gateway = false;
        let first = adapter("Intel(R) Ethernet Controller I225-V", ETH, 6, 14, Some(("192.168.1.20", 24)));
        let cards = select(&[second, first], None);
        assert_eq!(cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Intel(R) Ethernet Controller I225-V", "Realtek PCIe 2.5GbE Family Controller"]);
    }

    #[test]
    fn sortie_de_powercfg() {
        // Page de code de la console : « ® » abîmé, comparé sans lui.
        let armed = parse_armed("Intel\u{FFFD} Ethernet Connection I219-V\r\n\r\nNONE\r\n");
        assert_eq!(armed, vec!["intelethernetconnectioni219v".to_string(), "none".to_string()]);
        assert!(armed.contains(&normalized("Intel® Ethernet Connection I219-V")));
        assert!(!armed.contains(&normalized("Intel® Ethernet Connection I219-V #2")));
        assert!(parse_armed("").is_empty());
    }
}

#[cfg(all(test, target_os = "macos"))]
mod mac_tests {
    use std::net::Ipv4Addr;

    use super::mac::{ethernet_mbps, ether, ipv4, ports, wifi_rate};

    #[test]
    fn reads_the_port_speed() {
        let eth = "en8: flags=8863<UP>\n\tmedia: autoselect (2500Base-T <full-duplex>)\n\tstatus: active\n";
        assert_eq!(ethernet_mbps(eth), Some(2500));
        assert_eq!(ethernet_mbps("\tmedia: autoselect (1000baseT <full-duplex,flow-control>)\n"), Some(1000));
        assert_eq!(ethernet_mbps("\tmedia: autoselect (10GBase-T <full-duplex>)\n"), Some(10_000));
        assert_eq!(ethernet_mbps("\tmedia: autoselect (100baseTX <full-duplex>)\n"), Some(100));
        assert_eq!(ethernet_mbps("\tmedia: autoselect\n\tstatus: active\n"), None);
        assert_eq!(ethernet_mbps("\tmedia: autoselect (none)\n"), None);
        let wifi = r#"{"SPAirPortDataType":[{"spairport_airport_interfaces":[{"_name":"en0","spairport_current_network_information":{"spairport_network_phymode":"802.11ax","spairport_network_rate":1201}},{"_name":"awdl0"}]}]}"#;
        assert_eq!(wifi_rate(wifi, "en0"), Some(1201));
        assert_eq!(wifi_rate(wifi, "en1"), None);
        assert_eq!(wifi_rate("pas du json", "en0"), None);
    }

    #[test]
    fn reads_the_hardware_ports() {
        let text = "\nHardware Port: USB 10/100/1G/2.5G LAN\nDevice: en8\nEthernet Address: 00:e0:4c:68:02:9f\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: a4:fc:14:00:11:22\n\nHardware Port: Thunderbolt Bridge\nDevice: bridge0\nEthernet Address: N/A\n";
        let p = ports(text);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0], ("USB 10/100/1G/2.5G LAN".into(), "en8".into(), "00:E0:4C:68:02:9F".into()));
        assert_eq!(p[1].1, "en0");
    }

    #[test]
    fn reads_an_active_interface() {
        let text = "en0: flags=8863<UP,BROADCAST>\n\tether 32:6e:28:82:90:d7\n\tinet 192.168.1.49 netmask 0xffffff00 broadcast 192.168.1.255\n\tstatus: active\n";
        assert_eq!(ipv4(text), Some((Ipv4Addr::new(192, 168, 1, 49), Ipv4Addr::new(192, 168, 1, 255))));
        // L'adresse privée du Wi-Fi, pas celle de `networksetup`.
        assert_eq!(ether(text).as_deref(), Some("32:6E:28:82:90:D7"));
        assert_eq!(ether("utun4: flags=8051<UP>\n\tinet 10.0.0.1\n"), None);
        let no_bcast = "en8: flags=8863<UP>\n\tinet 10.0.0.7 netmask 0xffff0000\n";
        assert_eq!(ipv4(no_bcast), Some((Ipv4Addr::new(10, 0, 0, 7), Ipv4Addr::new(10, 0, 255, 255))));
        assert_eq!(ipv4("en5: flags=0<>\n\tstatus: inactive\n"), None);
        assert_eq!(ipv4("en6: flags=8863<UP>\n\tinet 169.254.3.4 netmask 0xffff0000 broadcast 169.254.255.255\n"), None);
    }
}
