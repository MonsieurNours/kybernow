//! Les réseaux de l'appareil lui-même : où il ne faut jamais écrire à la
//! demande de l'autre bout, et l'adresse IPv6 qu'il peut donner.

use std::net::{IpAddr, Ipv6Addr, SocketAddr};

use super::{public, public_v6};

/// Une adresse d'une interface de l'appareil.
#[derive(Debug, Clone)]
pub struct Iface {
    pub name: String,
    pub ip: IpAddr,
    /// Adresse IPv6 temporaire (RFC 8981) ; `None` : le système ne le dit pas.
    pub temporary: Option<bool>,
}

impl Iface {
    /// Un VPN : son adresse dirait où il mène, et le chemin ne serait pas direct.
    fn vpn(&self) -> bool {
        let n = self.name.to_ascii_lowercase();
        ["utun", "tun", "tap", "wg", "ppp", "ipsec", "tailscale", "zt", "nordlynx", "proton", "mullvad"].iter().any(|p| n.starts_with(p))
    }
}

/// Fabriquée d'après la carte réseau (EUI-64) : la même partout, elle suit
/// l'appareil d'un réseau à l'autre.
fn from_hardware(ip: Ipv6Addr) -> bool {
    let o = ip.octets();
    o[11] == 0xff && o[12] == 0xfe
}

/// `chosen` : l'adresse que le système prend vers Internet. Donnée seulement
/// si elle est temporaire, publique, et pas celle d'un VPN.
pub(super) fn own_v6(chosen: Ipv6Addr, ifaces: &[Iface]) -> Option<Ipv6Addr> {
    let i = ifaces.iter().find(|i| i.ip == IpAddr::V6(chosen))?;
    (public_v6(chosen) && !i.vpn() && i.temporary != Some(false) && !from_hardware(chosen)).then_some(chosen)
}

/// Où l'on accepte d'écrire : une adresse publique, hors des réseaux de cet
/// appareil et de sa propre box.
#[derive(Debug, Clone, Default)]
pub struct Guard {
    mine: Vec<IpAddr>,
    outside: Option<IpAddr>,
}

impl Guard {
    /// `mine` : les adresses de cet appareil ; `outside` : celle que le relais lui voit.
    pub fn new(mine: impl IntoIterator<Item = IpAddr>, outside: Option<IpAddr>) -> Guard {
        Guard { mine: mine.into_iter().map(|ip| ip.to_canonical()).collect(), outside: outside.map(|ip| ip.to_canonical()) }
    }

    /// L'adresse sous sa forme simple, si elle est permise.
    pub fn pass(&self, addr: SocketAddr) -> Option<SocketAddr> {
        let addr = public(addr)?;
        (self.outside != Some(addr.ip()) && !self.mine.iter().any(|mine| neighbours(*mine, addr.ip()))).then_some(addr)
    }
}

/// Le même réseau, de près : /24 en IPv4, /56 en IPv6 (ce qu'un opérateur
/// donne à une maison).
fn neighbours(a: IpAddr, b: IpAddr) -> bool {
    match (a, b) {
        (IpAddr::V4(a), IpAddr::V4(b)) => a.octets()[..3] == b.octets()[..3],
        (IpAddr::V6(a), IpAddr::V6(b)) => a.octets()[..7] == b.octets()[..7],
        _ => false,
    }
}

/// Les adresses de cet appareil. Vide si le système ne les donne pas.
#[cfg(unix)]
pub(super) fn interfaces() -> Vec<Iface> {
    use std::ffi::CStr;
    let mut out = Vec::new();
    let mut first: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY : la liste est celle de getifaddrs, lue avant freeifaddrs.
    unsafe {
        if libc::getifaddrs(&mut first) != 0 {
            return out;
        }
        let mut at = first;
        while let Some(i) = at.as_ref() {
            at = i.ifa_next;
            if i.ifa_addr.is_null() || i.ifa_name.is_null() {
                continue;
            }
            let ip = match i32::from((*i.ifa_addr).sa_family) {
                libc::AF_INET => IpAddr::from((*i.ifa_addr.cast::<libc::sockaddr_in>()).sin_addr.s_addr.to_ne_bytes()),
                libc::AF_INET6 => IpAddr::from((*i.ifa_addr.cast::<libc::sockaddr_in6>()).sin6_addr.s6_addr),
                _ => continue,
            };
            let name = CStr::from_ptr(i.ifa_name).to_string_lossy().into_owned();
            let temporary = match ip {
                IpAddr::V6(v6) if public_v6(v6) => temporary(&name, i.ifa_addr.cast()),
                _ => None,
            };
            out.push(Iface { name, ip, temporary });
        }
        libc::freeifaddrs(first);
    }
    out
}

/// Le noyau de Linux le dit dans `/proc/net/if_inet6` ; Android ne laisse pas
/// lire ce fichier, et prend toujours une adresse temporaire.
#[cfg(all(unix, not(target_vendor = "apple")))]
unsafe fn temporary(_name: &str, addr: *const libc::sockaddr_in6) -> Option<bool> {
    const TEMPORARY: u32 = 0x01;
    // SAFETY : une adresse IPv6 de la liste de getifaddrs.
    let ip = unsafe { (*addr).sin6_addr.s6_addr };
    let hex = crate::id::hex(&ip);
    let table = std::fs::read_to_string("/proc/net/if_inet6").ok()?;
    let line = table.lines().find(|l| l.starts_with(&hex))?;
    // adresse, interface, longueur, portée, drapeaux, nom
    u32::from_str_radix(line.split_whitespace().nth(4)?, 16).ok().map(|f| f & TEMPORARY != 0)
}

#[cfg(target_vendor = "apple")]
unsafe fn temporary(name: &str, addr: *const libc::sockaddr_in6) -> Option<bool> {
    /// `struct in6_ifreq` de <netinet6/in6_var.h> : un nom, puis une union.
    #[repr(C, align(8))]
    struct Request {
        name: [u8; 16],
        data: [u8; 272],
    }
    // _IOWR('i', 73, struct in6_ifreq)
    const SIOCGIFAFLAG_IN6: libc::c_ulong = 0xc120_6949;
    const IN6_IFF_TEMPORARY: u32 = 0x0080;
    if name.len() > 15 {
        return None;
    }
    let mut r = Request { name: [0; 16], data: [0; 272] };
    r.name[..name.len()].copy_from_slice(name.as_bytes());
    // SAFETY : une adresse de getifaddrs, copiée dans une union plus grande ;
    // l'appel ne lit et n'écrit que `r`.
    unsafe {
        let len = std::mem::size_of::<libc::sockaddr_in6>();
        r.data[..len].copy_from_slice(std::slice::from_raw_parts(addr.cast::<u8>(), len));
        let s = libc::socket(libc::AF_INET6, libc::SOCK_DGRAM, 0);
        if s < 0 {
            return None;
        }
        let ok = libc::ioctl(s, SIOCGIFAFLAG_IN6, &mut r) == 0;
        libc::close(s);
        ok.then(|| u32::from_ne_bytes([r.data[0], r.data[1], r.data[2], r.data[3]]) & IN6_IFF_TEMPORARY != 0)
    }
}

#[cfg(windows)]
pub(super) fn interfaces() -> Vec<Iface> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, IpSuffixOriginRandom, SOCKADDR_IN, SOCKADDR_IN6};
    // Types d'interface d'un tunnel (WireGuard, PPP, encapsulation).
    const TUNNELS: [u32; 3] = [23, 53, 131];
    let mut out = Vec::new();
    // Des mots de 8 octets : la structure en demande l'alignement.
    let mut buf = vec![0u64; 4096];
    for _ in 0..3 {
        let mut size = (buf.len() * 8) as u32;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        // SAFETY : `buf` fait `size` octets ; la liste rendue vit dans `buf`.
        unsafe {
            match GetAdaptersAddresses(u32::from(AF_UNSPEC), flags, std::ptr::null(), buf.as_mut_ptr().cast(), &mut size) {
                0 => {}
                // Trop petit : la taille voulue est dans `size`.
                111 => {
                    buf.resize(size as usize / 8 + 512, 0);
                    continue;
                }
                _ => return out,
            }
            let mut at: *const IP_ADAPTER_ADDRESSES_LH = buf.as_ptr().cast();
            while let Some(a) = at.as_ref() {
                at = a.Next;
                let name = if TUNNELS.contains(&a.IfType) { "tun" } else { "" };
                let mut u = a.FirstUnicastAddress;
                while let Some(x) = u.as_ref() {
                    u = x.Next;
                    let Some(sa) = x.Address.lpSockaddr.as_ref() else { continue };
                    let ip = match sa.sa_family {
                        AF_INET => IpAddr::from((*x.Address.lpSockaddr.cast::<SOCKADDR_IN>()).sin_addr.S_un.S_addr.to_ne_bytes()),
                        AF_INET6 => IpAddr::from((*x.Address.lpSockaddr.cast::<SOCKADDR_IN6>()).sin6_addr.u.Byte),
                        _ => continue,
                    };
                    out.push(Iface { name: name.into(), ip, temporary: Some(x.SuffixOrigin == IpSuffixOriginRandom) });
                }
            }
        }
        return out;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(name: &str, ip: &str, temporary: Option<bool>) -> Iface {
        Iface { name: name.into(), ip: ip.parse().unwrap(), temporary }
    }

    #[test]
    fn jamais_ses_propres_reseaux() {
        let g = Guard::new(["2a01:e0a:12:3400::5", "192.168.1.20", "82.64.1.2"].map(|s| s.parse().unwrap()), Some("::ffff:90.1.2.3".parse().unwrap()));
        let ok = |s: &str| g.pass(s.parse().unwrap()).is_some();
        assert!(ok("90.2.2.2:40000") && ok("[2a01:e0a:12:3500::9]:40000") && ok("82.64.2.2:40000") && ok("90.1.2.4:40000"));
        for s in ["[2a01:e0a:12:3400::9]:40000", "[2a01:e0a:12:34ff::9]:40000", "82.64.1.2:40000", "[::ffff:82.64.1.2]:40000", "82.64.1.77:40000", "90.1.2.3:40000", "192.168.1.1:40000"] {
            assert!(!ok(s), "{s}");
        }
    }

    #[test]
    fn une_adresse_temporaire_seulement() {
        let a = "2a01:e0a:1::a1b2:c3d4:e5f6";
        let own = |i: Iface| own_v6(a.parse().unwrap(), &[i]);
        assert!(own(iface("en0", a, Some(true))).is_some());
        assert!(own(iface("wlan0", a, None)).is_some(), "le système ne le dit pas");
        assert!(own(iface("en0", a, Some(false))).is_none(), "toujours la même");
        for vpn in ["utun4", "wg0", "tun0", "ppp0", "tailscale0"] {
            assert!(own(iface(vpn, a, Some(true))).is_none(), "{vpn}");
        }
        assert!(own_v6(a.parse().unwrap(), &[]).is_none());
        let hard = "2a01:e0a:1::211:22ff:fe33:4455";
        assert!(own_v6(hard.parse().unwrap(), &[iface("wlan0", hard, None)]).is_none(), "tirée de la carte réseau");
    }

    #[test]
    fn les_interfaces_se_lisent() {
        assert!(interfaces().iter().any(|i| i.ip.is_loopback()));
    }
}
