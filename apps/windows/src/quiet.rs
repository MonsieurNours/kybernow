//! Un son de l'interface pour la session, 12 dB plus bas (docs/sons.md) : `PlaySoundW` n'a pas de volume.

/// Le WAV de 16 bits, ses échantillons divisés par quatre ; rendu tel quel s'il est d'une autre forme.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn quieter(wav: &[u8]) -> Vec<u8> {
    let mut out = wav.to_vec();
    let number = |at: usize| wav.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut at = 12;
    while let Some(size) = number(at + 4) {
        let start = at + 8;
        if wav[at..].starts_with(b"fmt ") && wav.get(start + 14..start + 16) != Some(&[16, 0]) {
            return out;
        }
        if wav[at..].starts_with(b"data") {
            let end = (start + size).min(out.len());
            for s in out[start..end].chunks_exact_mut(2) {
                s.copy_from_slice(&(i16::from_le_bytes([s[0], s[1]]) / 4).to_le_bytes());
            }
            break;
        }
        at = start + size + size % 2;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn douze_decibels_plus_bas() {
        for wav in [&include_bytes!("../../../brand/v3/produits/sons/knock.wav")[..], include_bytes!("../../../brand/v3/produits/sons/clap.wav")] {
            let low = super::quieter(wav);
            let peak = |b: &[u8]| b[44..].chunks_exact(2).map(|s| i32::from(i16::from_le_bytes([s[0], s[1]])).abs()).max().unwrap();
            assert_eq!((low.len(), &low[..44]), (wav.len(), &wav[..44]));
            assert_eq!(peak(&low), peak(wav) / 4);
            assert!(peak(&low) > 500);
        }
        assert_eq!(super::quieter(b"RIFF"), b"RIFF");
    }
}
