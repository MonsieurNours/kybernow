//! Le réveil d'un ordinateur par une Station allumée de son réseau
//! (docs/reveil.md) : ce que le cœur des apps et Admin calculent de la même
//! façon. Le paquet magique, et le laissez-passer d'un appareil.
//!
//! Un ordinateur endormi ne peut plus dire qui a le droit de le réveiller. Il
//! le dit donc d'avance :
//!
//! 1. éveillé, il donne à chaque appareil un **billet** secret ([`ticket`]) ;
//! 2. il confie à l'autre Station, pour chacun de ces appareils, de quoi
//!    reconnaître un **laissez-passer** ([`check`]), jamais le billet ;
//! 3. l'appareil tire de son billet le laissez-passer de cette Station-là
//!    ([`pass`]) : présenté ailleurs, il ne vaut rien.

use ring::{digest, hmac};

use crate::id::base32_lower;

/// Ports du paquet magique : 9 (discard), l'usage, et 7 (echo), que
/// certaines cartes et certains routeurs attendent.
pub const PORTS: [u16; 2] = [9, 7];

/// Longueur du paquet magique : 6 octets `FF` et 16 fois l'adresse MAC.
pub const PACKET_LEN: usize = 6 + 16 * 6;

/// L'adresse MAC d'un texte : 12 chiffres hexadécimaux, séparés ou non par
/// `:`, `-`, `.` ou des espaces. `None` pour une adresse nulle ou de groupe
/// (premier octet impair, comme `FF:FF:FF:FF:FF:FF`) : aucune carte ne la porte.
pub fn parse_mac(text: &str) -> Option<[u8; 6]> {
    let digits: Vec<u8> = text
        .chars()
        .filter(|c| !matches!(c, ':' | '-' | '.') && !c.is_whitespace())
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()?;
    if digits.len() != 12 {
        return None;
    }
    let mut mac = [0u8; 6];
    for (i, pair) in digits.chunks(2).enumerate() {
        mac[i] = pair[0] << 4 | pair[1];
    }
    (mac != [0; 6] && mac[0] & 1 == 0).then_some(mac)
}

/// `AA:BB:CC:DD:EE:FF`.
pub fn format_mac(mac: [u8; 6]) -> String {
    mac.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

/// Le paquet magique d'une carte.
pub fn magic_packet(mac: [u8; 6]) -> [u8; PACKET_LEN] {
    let mut packet = [0xFFu8; PACKET_LEN];
    for chunk in packet[6..].chunks_exact_mut(6) {
        chunk.copy_from_slice(&mac);
    }
    packet
}

/// L'identifiant d'une Station ici : l'empreinte du certificat d'Admin, en 64
/// chiffres hexadécimaux minuscules, quelle que soit la forme reçue.
pub fn station_id(fingerprint: &str) -> Option<String> {
    let t = fingerprint.trim();
    let t = t.strip_prefix("sha256:").or_else(|| t.strip_prefix("SHA256:")).unwrap_or(t);
    let hex: String = t.chars().filter(|c| *c != ':').collect::<String>().to_ascii_lowercase();
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

/// Le billet d'un appareil, tiré du secret de l'ordinateur à réveiller.
/// `holder` désigne le compte et ce qui le lie à cet appareil : le billet
/// change avec lui, et ne se devine pas.
pub fn ticket(secret: &[u8], holder: &[&str]) -> String {
    let mut ctx = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, secret));
    ctx.update(b"kn-wake-ticket/1");
    for part in holder {
        ctx.update(&(part.len() as u32).to_be_bytes());
        ctx.update(part.as_bytes());
    }
    base32_lower(&ctx.sign().as_ref()[..20])
}

/// Le laissez-passer d'un billet pour une seule Station (`station_id`), que
/// l'appareil lui présente.
pub fn pass(ticket: &str, station_id: &str) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA256, ticket.as_bytes());
    base32_lower(&hmac::sign(&key, format!("kn-wake-pass/1\n{station_id}").as_bytes()).as_ref()[..20])
}

/// Ce que cette Station garde pour reconnaître un laissez-passer.
pub fn check(pass: &str) -> String {
    base32_lower(&digest::digest(&digest::SHA256, format!("kn-wake-check/1\n{pass}").as_bytes()).as_ref()[..20])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_laissez_passer_vaut_pour_une_seule_station() {
        let (a, b) = ("aa".repeat(32), "bb".repeat(32));
        let t = ticket(&[7; 32], &["k", "ipad", "preuve"]);
        assert_eq!(t, ticket(&[7; 32], &["k", "ipad", "preuve"]));
        assert_eq!(t.len(), 32);
        // Un autre secret, un autre appareil, un autre découpage : un autre billet.
        for other in [ticket(&[8; 32], &["k", "ipad", "preuve"]), ticket(&[7; 32], &["k", "ipad", "autre"]), ticket(&[7; 32], &["k", "ipadp", "reuve"])] {
            assert_ne!(t, other);
        }
        assert_ne!(pass(&t, &a), pass(&t, &b));
        assert_ne!(pass(&t, &a), t);
        assert_eq!(check(&pass(&t, &a)), check(&pass(&t, &a)));
        assert_ne!(check(&pass(&t, &a)), check(&pass(&t, &b)));
    }

    #[test]
    fn identifiant_d_une_station() {
        let id = "0a".repeat(32);
        let colons = format!("sha256:{}", vec!["0A"; 32].join(":"));
        assert_eq!(station_id(&colons).as_deref(), Some(id.as_str()));
        assert_eq!(station_id(&id).as_deref(), Some(id.as_str()));
        for bad in ["", "sha256:", "0a0a", "../../etc", &"zz".repeat(32)] {
            assert_eq!(station_id(bad), None, "{bad}");
        }
    }
}
