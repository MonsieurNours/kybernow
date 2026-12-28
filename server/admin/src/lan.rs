//! Sur quels réseaux locaux est cet ordinateur (docs/reveil.md, « Le même
//! réseau »).
//!
//! Deux ordinateurs sont voisins s'ils ont le **même routeur**, vu par son
//! adresse matérielle, et le même sous-réseau. La seule plage d'adresses ne
//! dit rien : 192.168.1.0/24 est celle de millions de foyers. Un réseau est
//! désigné par une empreinte de ces deux choses, jamais par elles.

use std::net::Ipv4Addr;

use sha2::{Digest, Sha256};

/// Une adresse de cet ordinateur, et le réseau où elle vaut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Network {
    pub ipv4: Ipv4Addr,
    pub prefix: u8,
    /// Empreinte du routeur et du sous-réseau.
    pub id: String,
}

fn mask(prefix: u8) -> u32 {
    match 32 - u32::from(prefix.min(32)) {
        32 => 0,
        bits => u32::MAX << bits,
    }
}

impl Network {
    pub fn new(ipv4: Ipv4Addr, prefix: u8, router: [u8; 6]) -> Self {
        let subnet = Ipv4Addr::from(u32::from(ipv4) & mask(prefix));
        let mut h = Sha256::new();
        h.update(b"kn-lan/1");
        h.update(router);
        h.update(subnet.octets());
        h.update([prefix]);
        Network { ipv4, prefix, id: hex::encode(&h.finalize()[..16]) }
    }

    /// Cette adresse est-elle joignable sans passer par le routeur ?
    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        self.prefix > 0 && (u32::from(ip) ^ u32::from(self.ipv4)) & mask(self.prefix) == 0
    }

    pub fn broadcast(&self) -> Ipv4Addr {
        crate::wake::broadcast(self.ipv4, self.prefix)
    }
}

/// Les réseaux de cet ordinateur qui ont un routeur connu. Lance des
/// programmes du système (Mac, Linux) : hors des fils d'Admin.
#[cfg_attr(test, allow(dead_code))]
pub fn networks() -> Vec<Network> {
    platform::networks()
}

/// L'adresse matérielle vue en ce moment à cette adresse du réseau local
/// (ARP) : celle de qui vient de parler. De même, hors des fils d'Admin.
#[cfg_attr(test, allow(dead_code))]
pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> {
    platform::neighbour(ip)
}

/// Les routes par défaut de `netstat -rn -f inet` : (routeur, interface).
/// Celles d'un VPN n'ont pas d'adresse de routeur (`link#24`).
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn netstat_defaults(text: &str) -> Vec<(Ipv4Addr, String)> {
    text.lines()
        .filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            (w.len() >= 4 && w[0] == "default").then(|| Some((w[1].parse().ok()?, w[3].to_string())))?
        })
        .collect()
}

/// `? (192.168.1.1) at 0:11:22:a:44:55 on en0 …` : macOS n'écrit pas les zéros de tête.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn arp_reply(text: &str) -> Option<[u8; 6]> {
    let word = text.split_whitespace().skip_while(|w| *w != "at").nth(1)?;
    let bytes: Vec<u8> = word.split(':').map(|b| u8::from_str_radix(b, 16).ok()).collect::<Option<_>>()?;
    router_mac(bytes.try_into().ok()?)
}

fn router_mac(mac: [u8; 6]) -> Option<[u8; 6]> {
    (mac != [0; 6] && mac[0] & 1 == 0).then_some(mac)
}

/// `inet 192.168.1.49 netmask 0xffffff00` de `ifconfig`.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn ifconfig_inet(text: &str) -> Option<(Ipv4Addr, u8)> {
    text.lines().find_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        (w.first() == Some(&"inet") && w.get(2) == Some(&"netmask")).then_some(())?;
        let mask = u32::from_str_radix(w.get(3)?.trim_start_matches("0x"), 16).ok()?;
        (mask.leading_ones() == mask.count_ones()).then_some(())?;
        Some((w[1].parse().ok()?, mask.count_ones() as u8))
    })
}

/// Les routes par défaut de `/proc/net/route` : (routeur, interface).
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn proc_defaults(text: &str) -> Vec<(Ipv4Addr, String)> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            // Iface Destination Gateway Flags RefCnt Use Metric Mask …
            let w: Vec<&str> = l.split_whitespace().collect();
            (w.len() >= 8 && w[1] == "00000000" && w[7] == "00000000" && w[2] != "00000000").then_some(())?;
            // Écrit dans l'ordre des octets de la machine.
            let gateway = u32::from_str_radix(w[2], 16).ok()?;
            Some((Ipv4Addr::from(gateway.to_ne_bytes()), w[0].to_string()))
        })
        .collect()
}

/// L'adresse matérielle d'un voisin dans `/proc/net/arp` ; `interface` : par
/// cette prise seulement.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn proc_arp(text: &str, ip: Ipv4Addr, interface: Option<&str>) -> Option<[u8; 6]> {
    text.lines().skip(1).find_map(|l| {
        // IP address, HW type, Flags, HW address, Mask, Device
        let w: Vec<&str> = l.split_whitespace().collect();
        (w.len() >= 6 && w[0].parse() == Ok(ip) && interface.is_none_or(|i| i == w[5])).then(|| kybernow_tunnel::wake::parse_mac(w[3]))?
    })
}

#[cfg(all(target_os = "macos", not(test)))]
mod platform {
    use std::net::Ipv4Addr;

    use super::{Network, arp_reply, ifconfig_inet, netstat_defaults};

    pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> {
        arp_reply(&run("/usr/sbin/arp", &["-n", &ip.to_string()]))
    }

    fn run(program: &str, args: &[&str]) -> String {
        std::process::Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
    }

    pub fn networks() -> Vec<Network> {
        netstat_defaults(&run("/usr/sbin/netstat", &["-rn", "-f", "inet"]))
            .into_iter()
            // Les vraies prises : ni VPN, ni ponts de machines virtuelles.
            .filter(|(_, interface)| interface.starts_with("en"))
            .filter_map(|(router, interface)| {
                let (ipv4, prefix) = ifconfig_inet(&run("/sbin/ifconfig", &[&interface]))?;
                let mac = arp_reply(&run("/usr/sbin/arp", &["-n", "-i", &interface, &router.to_string()]))?;
                Some(Network::new(ipv4, prefix, mac))
            })
            .collect()
    }
}

#[cfg(all(target_os = "linux", not(test)))]
mod platform {
    use std::net::Ipv4Addr;

    use super::{Network, proc_arp, proc_defaults};

    pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> {
        proc_arp(&std::fs::read_to_string("/proc/net/arp").ok()?, ip, None)
    }

    pub fn networks() -> Vec<Network> {
        let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
        let out = std::process::Command::new("ip").args(["-4", "-o", "addr", "show"]).env("LC_ALL", "C").output();
        let addresses = out.map(|o| crate::linux_net::parse_ip_addr(&String::from_utf8_lossy(&o.stdout))).unwrap_or_default();
        let arp = read("/proc/net/arp");
        proc_defaults(&read("/proc/net/route"))
            .into_iter()
            .filter_map(|(router, interface)| {
                let mac = proc_arp(&arp, router, Some(&interface))?;
                let (_, ipv4, prefix) = addresses.iter().find(|(name, ip, _)| *name == interface && !ip.is_link_local())?;
                Some(Network::new(*ipv4, *prefix, mac))
            })
            .collect()
    }
}

#[cfg(all(windows, not(test)))]
mod platform {
    use std::net::Ipv4Addr;

    use windows_sys::Win32::NetworkManagement::IpHelper::SendARP;

    use super::{Network, router_mac};

    /// Depuis cette adresse, ou celle que Windows choisit.
    fn arp(ip: Ipv4Addr, from: Option<Ipv4Addr>) -> Option<[u8; 6]> {
        let mut mac = [0u8; 8];
        let mut len = mac.len() as u32;
        let addr = |ip: Ipv4Addr| u32::from_ne_bytes(ip.octets());
        let status = unsafe { SendARP(addr(ip), from.map_or(0, addr), mac.as_mut_ptr().cast(), &mut len) };
        let mac: [u8; 6] = mac[..6].try_into().ok()?;
        (status == 0 && len == 6).then(|| router_mac(mac)).flatten()
    }

    pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> {
        arp(ip, None)
    }

    pub fn networks() -> Vec<Network> {
        crate::wake::routers()
            .into_iter()
            .filter_map(|(ipv4, prefix, router)| Some(Network::new(ipv4, prefix, arp(router, Some(ipv4))?)))
            .collect()
    }
}

/// Les essais ne lisent pas le réseau de la machine qui les fait.
#[cfg(any(test, not(any(windows, target_os = "macos", target_os = "linux"))))]
#[cfg_attr(test, allow(dead_code))]
mod platform {
    pub fn networks() -> Vec<super::Network> {
        Vec::new()
    }

    pub fn neighbour(_: std::net::Ipv4Addr) -> Option<[u8; 6]> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: [u8; 6] = [0x00, 0x11, 0x22, 0x0A, 0x44, 0x55];

    #[test]
    fn meme_plage_autre_routeur_autre_reseau() {
        let here = Network::new(Ipv4Addr::new(192, 168, 1, 20), 24, BOX);
        assert_eq!(here.id, Network::new(Ipv4Addr::new(192, 168, 1, 77), 24, BOX).id);
        assert_ne!(here.id, Network::new(Ipv4Addr::new(192, 168, 1, 20), 24, [2, 0, 0, 0, 0, 1]).id, "un autre foyer");
        assert_ne!(here.id, Network::new(Ipv4Addr::new(192, 168, 2, 20), 24, BOX).id, "un autre sous-réseau du même routeur");
        assert_ne!(here.id, Network::new(Ipv4Addr::new(192, 168, 1, 20), 16, BOX).id);
        assert!(here.contains(Ipv4Addr::new(192, 168, 1, 254)) && !here.contains(Ipv4Addr::new(192, 168, 2, 1)));
        assert_eq!(here.broadcast(), Ipv4Addr::new(192, 168, 1, 255));
        // Ni l'adresse ni le routeur ne se lisent dans l'empreinte.
        assert!(!here.id.contains("0011220a4455") && here.id.len() == 32);
    }

    #[test]
    fn lu_sur_mac() {
        let netstat = "Routing tables\n\nInternet:\nDestination        Gateway            Flags               Netif Expire\n\
            default            192.168.1.1        UGScg                 en8       \ndefault            link#24            UCSIg               utun4       \n127                127.0.0.1          UCS                   lo0       \n";
        assert_eq!(netstat_defaults(netstat), vec![(Ipv4Addr::new(192, 168, 1, 1), "en8".to_string())]);
        assert_eq!(arp_reply("? (192.168.1.1) at 0:11:22:a:44:55 on en8 ifscope [ethernet]\n"), Some(BOX));
        assert_eq!(arp_reply("? (192.168.1.1) at (incomplete) on en8 ifscope [ethernet]\n"), None);
        assert_eq!(arp_reply("192.168.1.1 (192.168.1.1) -- no entry\n"), None);
        let ifconfig = "en8: flags=8863<UP>\n\tether 32:6e:28:82:90:d7\n\tinet6 fe80::1%en8 prefixlen 64\n\tinet 192.168.1.49 netmask 0xffffff00 broadcast 192.168.1.255\n";
        assert_eq!(ifconfig_inet(ifconfig), Some((Ipv4Addr::new(192, 168, 1, 49), 24)));
        assert_eq!(ifconfig_inet("\tinet 10.0.0.1 netmask 0xff00ff00\n"), None);
    }

    #[test]
    fn lu_sous_linux() {
        let gateway = format!("{:08X}", u32::from_ne_bytes([192, 168, 1, 1]));
        let route = format!("Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\nenp3s0\t00000000\t{gateway}\t0003\t0\t0\t100\t00000000\t0\ntun0\t00000000\t00000000\t0001\t0\t0\t50\t00000000\t0\n");
        assert_eq!(proc_defaults(&route), vec![(Ipv4Addr::new(192, 168, 1, 1), "enp3s0".to_string())]);
        let arp = "IP address       HW type     Flags       HW address            Mask     Device\n192.168.1.1      0x1         0x2         00:11:22:0a:44:55     *        wlp2s0\n192.168.1.1      0x1         0x2         00:11:22:0a:44:55     *        enp3s0\n192.168.1.9      0x1         0x0         00:00:00:00:00:00     *        enp3s0\n";
        assert_eq!(proc_arp(arp, Ipv4Addr::new(192, 168, 1, 1), Some("enp3s0")), Some(BOX));
        assert_eq!(proc_arp(arp, Ipv4Addr::new(192, 168, 1, 9), Some("enp3s0")), None);
        assert_eq!(proc_arp(arp, Ipv4Addr::new(192, 168, 1, 1), Some("eth9")), None);
        assert_eq!(proc_arp(arp, Ipv4Addr::new(192, 168, 1, 1), None), Some(BOX));
    }
}
