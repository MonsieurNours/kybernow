//! L'icône de KyberNow Link près de l'horloge : le tracé de la marque pour l'état du moment, en une couleur (brand/v3,
//! « Icônes système »), et le point de couleur des menus. Sans rien de Windows : testé sur le Mac.

use brand::{Product, State, drawn_size, mask};

use crate::menu::Look;

#[path = "../../../brand/v3/produits/icones-systeme/rust/tray_icons.rs"]
#[allow(dead_code)]
mod brand;

/// Quatre octets par pixel, `ink` partout (0 : noir, sur une barre claire ; 255 : blanc) et la transparence du tracé.
/// Chaque taille a le sien, au pixel : un multiple exact est agrandi sans lissage, les autres sont centrées.
pub fn rgba(size: u32, look: Look, ink: u8) -> Option<Vec<u8>> {
    let state = State::ALL[look as usize];
    let drawn = drawn_size(size);
    let mut decoder = png::Decoder::new(std::io::Cursor::new(mask(Product::Link, state, drawn)?));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let step = reader.next_frame(&mut buf).ok()?.color_type.samples();
    let k = (size / drawn).max(1);
    let margin = (size - drawn * k) / 2;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..drawn * k {
        for x in 0..drawn * k {
            // La dernière composante est la transparence.
            let alpha = buf[((y / k * drawn + x / k) as usize + 1) * step - 1];
            let at = (((y + margin) * size + x + margin) * 4) as usize;
            out[at..at + 4].copy_from_slice(&[ink, ink, ink, alpha]);
        }
    }
    Some(out)
}

/// Le point de couleur d'un ordinateur dans le menu de l'icône (son état),
/// en RGBA non prémultiplié : un disque de la moitié de `size`, centré, net
/// à 100, 150 et 200 % (16, 24 et 32 px).
pub fn dot(size: u32, rgb: [u8; 3]) -> Vec<u8> {
    let r = f64::from(size) / 4.0;
    let c = f64::from(size) / 2.0;
    /// Points par axe et par pixel : le bord du disque est lisse.
    const SAMPLES: u32 = 8;
    let n = SAMPLES;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0u32;
            for sy in 0..n {
                for sx in 0..n {
                    let x = f64::from(px) + (f64::from(sx) + 0.5) / f64::from(n) - c;
                    let y = f64::from(py) + (f64::from(sy) + 0.5) / f64::from(n) - c;
                    hits += u32::from(x * x + y * y <= r * r);
                }
            }
            let o = ((py * size + px) * 4) as usize;
            out[o..o + 3].copy_from_slice(&rgb);
            out[o + 3] = ((f64::from(hits) / f64::from(n * n)) * 255.0).round() as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_etat_a_chaque_taille() {
        for look in Look::ALL {
            for size in [16, 18, 20, 24, 28, 32, 36, 40, 48, 64] {
                let px = rgba(size, look, 255).unwrap();
                assert!(px.chunks(4).any(|p| p[3] == 255) && px.chunks(4).any(|p| p[3] == 0), "{look:?} {size}");
            }
        }
    }

    /// Le même ordre que les tracés de la marque : un état ne prend jamais le dessin d'un autre.
    #[test]
    fn meme_ordre_que_la_marque() {
        assert_eq!(Look::ALL.map(|l| format!("{l:?}")), State::ALL.map(|s| format!("{s:?}")));
    }

    #[test]
    fn point_de_couleur() {
        let px = dot(16, [1, 2, 3]);
        assert_eq!(&px[(8 * 16 + 8) * 4..][..4], &[1, 2, 3, 255]);
        assert_eq!(px[3], 0);
    }
}
