//! L'icône près de l'horloge : le tracé de la marque pour l'état du moment, en
//! une couleur (brand/v3, « Icônes système »).

pub use station_view::Look;

#[cfg(windows)]
pub use windows::icon;

#[cfg(windows)]
#[path = "../../../brand/v3/produits/icones-systeme/rust/tray_icons.rs"]
#[allow(dead_code)]
mod brand;

#[cfg(windows)]
mod windows {
    use anyhow::{Context, Result};
    use tray_icon::Icon;

    use super::Look;
    use super::brand::{Product, State, drawn_size, mask};

    /// L'icône à `size` pixels, en noir (`dark`) sur une barre claire, sinon en blanc.
    pub fn icon(look: Look, size: u32, dark: bool) -> Result<Icon> {
        let state = State::ALL.into_iter().zip(Look::ALL).find(|(_, l)| *l == look).map(|(s, _)| s).context("état")?;
        Icon::from_rgba(paint(state, size, if dark { 0 } else { 255 })?, size, size).context("icône")
    }

    /// Chaque taille a son tracé au pixel : un multiple exact est agrandi sans
    /// lissage, les autres sont centrées.
    pub fn paint(state: State, size: u32, ink: u8) -> Result<Vec<u8>> {
        let drawn = drawn_size(size);
        let data = mask(Product::Station, state, drawn).context("tracé")?;
        let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let mut buf = vec![0; reader.output_buffer_size().context("PNG")?];
        let info = reader.next_frame(&mut buf)?;
        let step = info.color_type.samples();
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
        Ok(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn chaque_etat_a_chaque_taille() {
            for state in State::ALL {
                for size in [16, 18, 20, 24, 28, 32, 36, 40, 48, 64] {
                    let px = paint(state, size, 255).unwrap();
                    assert!(px.chunks(4).any(|p| p[3] == 255) && px.chunks(4).any(|p| p[3] == 0), "{state:?} {size}");
                }
            }
        }
    }
}

/// Le nom du dessin dans le thème d'icônes, que GNOME et Plasma recolorent
/// eux-mêmes (`brand/v3/produits/linux/icons`, posés par le paquet).
#[cfg(target_os = "linux")]
pub fn themed(look: Look) -> String {
    format!("fr.leslignesclaires.kybernow.station-{}-symbolic", look.name())
}
