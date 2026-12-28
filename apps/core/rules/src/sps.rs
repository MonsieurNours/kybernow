//! Les paramètres d'un flux H.264 ou HEVC (Annex B) tels qu'un décodeur les
//! demande à l'ouverture : les unités VPS, SPS et PPS (le `csd-0` de
//! MediaCodec), et la taille exacte de l'image écrite dans le SPS.

use super::nal;

/// Les unités de paramètres de `data` (H.264 : SPS puis PPS ; HEVC : VPS, SPS
/// puis PPS), dans l'ordre, une fois chacune, sans code de départ. `data` :
/// le paquet de configuration, ou une image clé qui porte ses paramètres. Les
/// tranches ne sont pas parcourues.
pub fn parameter_sets(data: &[u8], hevc: bool) -> Vec<&[u8]> {
    let mut out: Vec<&[u8]> = Vec::new();
    for start in nal::starts(data) {
        let Some(&first) = data.get(start) else { break };
        let (slice, wanted) = if hevc {
            let kind = (first >> 1) & 0x3f;
            (kind < 32, (32..=34).contains(&kind))
        } else {
            let kind = first & 0x1f;
            ((1..=5).contains(&kind), kind == 7 || kind == 8)
        };
        if slice {
            break;
        }
        if wanted {
            let unit = nal::unit_at(data, start);
            if !out.contains(&unit) {
                out.push(unit);
            }
        }
    }
    out
}

/// Ces unités bout à bout, chacune derrière un code de départ de quatre octets.
pub fn annex_b(units: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(units.iter().map(|u| u.len() + 4).sum());
    for u in units {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(u);
    }
    out
}

/// La taille de l'image (recadrage compris) d'après le premier SPS de
/// `units` ; `None` s'il manque ou ne se lit pas.
pub fn size(units: &[&[u8]], hevc: bool) -> Option<(u32, u32)> {
    let sps = units.iter().find(|u| if hevc { nal::hevc_type(u) == Some(33) } else { nal::h264_type(u) == Some(7) })?;
    let raw = nal::unescape(sps);
    let (w, h) = if hevc { hevc_size(raw.get(2..)?) } else { h264_size(raw.get(1..)?) }?;
    ((16..=16384).contains(&w) && (16..=16384).contains(&h)).then_some((w, h))
}

/// Lecture bit à bit, du plus fort au plus faible.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let b = self.data.get(self.at / 8)? >> (7 - self.at % 8) & 1;
        self.at += 1;
        Some(b as u32)
    }

    fn bits(&mut self, n: u32) -> Option<u32> {
        (0..n).try_fold(0u32, |v, _| Some(v << 1 | self.bit()?))
    }

    fn skip(&mut self, n: usize) {
        self.at += n;
    }

    /// Code d'Exp-Golomb sans signe (`ue(v)`).
    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        Some((1u32 << zeros) - 1 + self.bits(zeros)?)
    }

    fn se(&mut self) -> Option<i32> {
        let v = self.ue()? as i64;
        Some(if v % 2 == 1 { (v + 1) / 2 } else { -(v / 2) } as i32)
    }
}

/// Pas de recadrage : (horizontal, vertical) selon le format de couleur.
fn crop_units(chroma: u32) -> (u32, u32) {
    match chroma {
        1 => (2, 2),
        2 => (2, 1),
        _ => (1, 1),
    }
}

fn cropped(full: u32, unit: u32, before: u32, after: u32) -> Option<u32> {
    full.checked_sub(before.checked_add(after)?.checked_mul(unit)?)
}

fn hevc_size(rbsp: &[u8]) -> Option<(u32, u32)> {
    let mut b = Bits { data: rbsp, at: 0 };
    b.skip(4);
    let sub_layers = b.bits(3)?;
    b.skip(1);
    // profile_tier_level : profil général (88 bits) et niveau (8 bits), puis les sous-couches.
    b.skip(96);
    let present: Vec<(u32, u32)> = (0..sub_layers).map(|_| Some((b.bit()?, b.bit()?))).collect::<Option<_>>()?;
    if sub_layers > 0 {
        b.skip(2 * (8 - sub_layers as usize));
    }
    for (profile, level) in present {
        b.skip(88 * profile as usize + 8 * level as usize);
    }
    b.ue()?;
    let chroma = b.ue()?;
    if chroma == 3 {
        b.skip(1);
    }
    let (w, h) = (b.ue()?, b.ue()?);
    if b.bit()? == 0 {
        return Some((w, h));
    }
    let (left, right, top, bottom) = (b.ue()?, b.ue()?, b.ue()?, b.ue()?);
    let (ux, uy) = crop_units(chroma);
    Some((cropped(w, ux, left, right)?, cropped(h, uy, top, bottom)?))
}

fn h264_size(rbsp: &[u8]) -> Option<(u32, u32)> {
    let mut b = Bits { data: rbsp, at: 0 };
    let profile = b.bits(8)?;
    b.skip(16);
    b.ue()?;
    let mut chroma = 1;
    if [100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134, 135].contains(&profile) {
        chroma = b.ue()?;
        if chroma == 3 {
            b.skip(1);
        }
        b.ue()?;
        b.ue()?;
        b.skip(1);
        if b.bit()? == 1 {
            for i in 0..if chroma == 3 { 12 } else { 8 } {
                if b.bit()? == 1 {
                    let (mut last, mut next) = (8i32, 8i32);
                    for _ in 0..if i < 6 { 16 } else { 64 } {
                        if next != 0 {
                            next = (last + b.se()?).rem_euclid(256);
                        }
                        last = if next == 0 { last } else { next };
                    }
                }
            }
        }
    }
    b.ue()?;
    match b.ue()? {
        0 => {
            b.ue()?;
        }
        1 => {
            b.skip(1);
            b.se()?;
            b.se()?;
            for _ in 0..b.ue()?.min(255) {
                b.se()?;
            }
        }
        _ => {}
    }
    b.ue()?;
    b.skip(1);
    let w = b.ue()?.checked_add(1)?.checked_mul(16)?;
    let map = b.ue()?.checked_add(1)?.checked_mul(16)?;
    let frame_only = b.bit()?;
    let fields = 2 - frame_only;
    if frame_only == 0 {
        b.skip(1);
    }
    let h = map.checked_mul(fields)?;
    b.skip(1);
    if b.bit()? == 0 {
        return Some((w, h));
    }
    let (left, right, top, bottom) = (b.ue()?, b.ue()?, b.ue()?, b.ue()?);
    let (ux, uy) = crop_units(chroma);
    Some((cropped(w, ux, left, right)?, cropped(h, uy * fields, top, bottom)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Écrit des bits, pour fabriquer des SPS.
    #[derive(Default)]
    struct W(Vec<bool>);
    impl W {
        fn u(&mut self, n: u32, v: u32) -> &mut Self {
            for i in (0..n).rev() {
                self.0.push(v >> i & 1 == 1);
            }
            self
        }
        fn ue(&mut self, v: u32) -> &mut Self {
            let n = 32 - (v + 1).leading_zeros();
            self.u(n - 1, 0).u(n, v + 1)
        }
        /// Avec les octets d'émulation d'un vrai flux.
        fn nal(&self, header: &[u8]) -> Vec<u8> {
            let mut out = header.to_vec();
            let mut zeros = 0;
            for c in self.0.chunks(8) {
                let b = c.iter().enumerate().fold(0u8, |b, (i, &x)| b | (x as u8) << (7 - i));
                if zeros >= 2 && b <= 3 {
                    out.push(3);
                    zeros = 0;
                }
                zeros = if b == 0 { zeros + 1 } else { 0 };
                out.push(b);
            }
            out
        }
    }

    fn hevc_sps(w: u32, h: u32, bottom: u32, sub_layers: u32) -> Vec<u8> {
        let mut b = W::default();
        b.u(4, 0).u(3, sub_layers).u(1, 1);
        for _ in 0..12 {
            b.u(8, 0);
        }
        if sub_layers > 0 {
            for _ in 0..sub_layers {
                b.u(2, 0b11);
            }
            b.u(2 * (8 - sub_layers), 0);
            for _ in 0..sub_layers * 12 {
                b.u(8, 0x55);
            }
        }
        b.ue(0).ue(1).ue(w).ue(h).u(1, 1).ue(0).ue(0).ue(0).ue(bottom).u(8, 0x80);
        b.nal(&[0x42, 0x01])
    }

    fn h264_sps(profile: u32, w: u32, h: u32, bottom: u32) -> Vec<u8> {
        let mut b = W::default();
        b.u(8, profile).u(8, 0).u(8, 42).ue(0);
        if profile == 100 {
            b.ue(1).ue(0).ue(0).u(1, 0).u(1, 0);
        }
        b.ue(0).ue(2).ue(1).u(1, 0).ue(w / 16 - 1).ue(h / 16 - 1).u(1, 1).u(1, 1).u(1, 1).ue(0).ue(0).ue(0).ue(bottom).u(8, 0x80);
        b.nal(&[0x67])
    }

    #[test]
    fn taille_du_sps() {
        for (sub, name) in [(0, "simple"), (2, "avec sous-couches")] {
            let sps = hevc_sps(1920, 1088, 4, sub);
            assert_eq!(size(&[&sps], true), Some((1920, 1080)), "HEVC {name}");
        }
        assert_eq!(size(&[&h264_sps(100, 1920, 1088, 4)], false), Some((1920, 1080)));
        assert_eq!(size(&[&h264_sps(66, 1280, 720, 0)], false), Some((1280, 720)));
        // Un SPS réel de x264 (profil haut, 1920 × 1080).
        let x264 = [0x67, 0x64, 0x00, 0x28, 0xac, 0xd9, 0x40, 0x78, 0x02, 0x27, 0xe5, 0xc0, 0x44, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c, 0x60, 0xc6, 0x58];
        assert_eq!(size(&[&x264], false), Some((1920, 1080)));
    }

    #[test]
    fn sps_illisible() {
        let sps = hevc_sps(1920, 1088, 4, 0);
        assert_eq!(size(&[], true), None);
        assert_eq!(size(&[&sps[..8]], true), None, "tronqué");
        assert_eq!(size(&[&sps], false), None, "pas du H.264");
        assert_eq!(size(&[&[0x67][..]], false), None);
        assert_eq!(size(&[&hevc_sps(1920, 1088, 4000, 0)], true), None, "recadrage plus grand que l'image");
        // N'importe quels octets : jamais de panique.
        for seed in 0..2000u32 {
            let bytes: Vec<u8> = (0..40u32).map(|i| (seed.wrapping_mul(2654435761).wrapping_add(i.wrapping_mul(40503)) >> 7) as u8).collect();
            let hevc = [&[0x42, 0x01][..], &bytes].concat();
            let avc = [&[0x67][..], &bytes].concat();
            let _ = (size(&[&hevc], true), size(&[&avc], false));
        }
    }

    #[test]
    fn unites_de_parametres() {
        // VPS, SPS, PPS, un SEI, puis une image clé : la tranche arrête la lecture.
        let data = [0, 0, 0, 1, 0x40, 1, 7, 0, 0, 0, 1, 0x42, 1, 8, 0, 0, 1, 0x44, 1, 9, 0, 0, 1, 0x4e, 1, 1, 0, 0, 1, 0x26, 1, 5, 0, 0, 1, 0x44, 1, 6];
        let units = parameter_sets(&data, true);
        assert_eq!(units, [&[0x40, 1, 7][..], &[0x42, 1, 8][..], &[0x44, 1, 9][..]]);
        assert_eq!(annex_b(&units), [0, 0, 0, 1, 0x40, 1, 7, 0, 0, 0, 1, 0x42, 1, 8, 0, 0, 0, 1, 0x44, 1, 9]);
        // Répétées (configuration, puis image clé) : une fois.
        let twice = [&data[..20], &data[..]].concat();
        assert_eq!(parameter_sets(&twice, true).len(), 3);
        assert_eq!(parameter_sets(&[0, 0, 1, 0x67, 1, 0, 0, 1, 0x68, 2, 0, 0, 1, 0x65, 3], false), [&[0x67, 1][..], &[0x68, 2][..]]);
        assert!(parameter_sets(&[0, 0, 1, 0x26, 1, 5], true).is_empty());
    }
}
