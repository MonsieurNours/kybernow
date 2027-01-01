//! Ajout d'un appareil par code (docs/droits.md) : le code à six chiffres que l'app et la Station calculent chacune de leur
//! côté, à partir de deux valeurs tirées au hasard et du certificat de la Station.
//!
//! 1. L'app se présente ; la Station tire la sienne et n'en donne que l'engagement ([`commitment`]).
//! 2. L'app donne la sienne ; la Station montre la demande et donne la valeur qu'elle avait engagée.
//! 3. L'app vérifie l'engagement ([`opens`]). Chacun calcule le code ([`code`]), qui ne circule jamais : l'app avec
//!    l'empreinte qu'elle voit, la Station avec la sienne. La personne compare les deux.

use ring::digest::{Context, SHA256};

/// Une valeur tirée au hasard : 32 octets, en hexadécimal quand elle circule.
pub type Nonce = [u8; 32];

const COMMIT: &[u8] = b"kn-pair/2 commit";
const CODE: &[u8] = b"kn-pair/2 code";

pub fn nonce() -> Nonce {
    crate::id::random_bytes()
}

pub fn to_hex(n: &Nonce) -> String {
    crate::id::hex(n)
}

/// 64 caractères hexadécimaux, rien d'autre.
pub fn from_hex(s: &str) -> Option<Nonce> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// L'engagement de la Station sur sa valeur, avant de connaître celle de l'app.
pub fn commitment(station: &Nonce) -> String {
    let mut h = Context::new(&SHA256);
    h.update(COMMIT);
    h.update(station);
    crate::id::hex(h.finish().as_ref())
}

/// La valeur donnée est-elle celle qui était engagée ?
pub fn opens(commit: &str, station: &Nonce) -> bool {
    commitment(station) == commit
}

/// Les six chiffres. `device` et `name` : l'identifiant et le nom de l'appareil, tels qu'envoyés. Rien si l'empreinte n'en
/// est pas une.
pub fn code(fingerprint: &str, app: &Nonce, station: &Nonce, device: &str, name: &str) -> Option<String> {
    let fingerprint = crate::id::normalize_fingerprint(fingerprint)?;
    let mut h = Context::new(&SHA256);
    h.update(CODE);
    for field in [fingerprint.as_bytes(), app, station, device.as_bytes(), name.as_bytes()] {
        h.update(&(field.len() as u64).to_be_bytes());
        h.update(field);
    }
    let digest = h.finish();
    let head: [u8; 8] = digest.as_ref()[..8].try_into().ok()?;
    Some(format!("{:06}", u64::from_be_bytes(head) % 1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Nonce = [1; 32];
    const S: Nonce = [2; 32];

    fn print(of: &[u8]) -> String {
        crate::id::fingerprint(of)
    }

    /// Ces valeurs sont aussi celles des essais d'Admin et du cœur : elles ne changent pas sans une nouvelle version du calcul.
    #[test]
    fn valeurs_fixes() {
        assert_eq!(commitment(&S), "30837ebb60ae94016056e1210fb5d9867c30a74fe71aa4eeff35af84cc71733f");
        assert_eq!(code(&print(b"station"), &A, &S, "appareil-1", "Télé du salon").as_deref(), Some("101945"));
    }

    #[test]
    fn chaque_valeur_compte() {
        let fp = print(b"station");
        let of = |fp: &str, a: &Nonce, s: &Nonce, d: &str, n: &str| code(fp, a, s, d, n).unwrap();
        let base = of(&fp, &A, &S, "ab", "c");
        assert_eq!(base.len(), 6);
        for other in [
            of(&print(b"autre"), &A, &S, "ab", "c"),
            of(&fp, &S, &S, "ab", "c"),
            of(&fp, &A, &A, "ab", "c"),
            of(&fp, &A, &S, "a", "bc"),
            of(&fp, &A, &S, "ab", "d"),
        ] {
            assert_ne!(base, other);
        }
        assert_eq!(base, of(&fp.to_uppercase().replace("SHA256:", "sha256:"), &A, &S, "ab", "c"), "l'écriture de l'empreinte ne compte pas");
        assert_eq!(code("sha256:12", &A, &S, "ab", "c"), None);
    }

    #[test]
    fn engagement() {
        let n = nonce();
        assert_ne!(n, nonce());
        assert!(opens(&commitment(&n), &n));
        assert!(!opens(&commitment(&n), &S));
        assert!(!opens("", &n));
        assert_eq!(from_hex(&to_hex(&n)), Some(n));
        for bad in ["", "00", &"g".repeat(64), &"0".repeat(63), &"é".repeat(32)] {
            assert_eq!(from_hex(bad), None);
        }
    }
}
