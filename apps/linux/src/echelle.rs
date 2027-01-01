//! L'échelle du bureau (150 %, 200 %…) : combien de pixels font un point de l'interface, et les pixels réels d'un écran.
//!
//! Sous Wayland, SDL compte en points : la fenêtre et le rendu donnent l'échelle, et la sortie de Wayland les pixels réels.
//! Sous X11, tout est en pixels : l'échelle vient des sorties de Wayland derrière Xwayland, ou de `Xft.dpi`. Sous gamescope
//! et sans bureau (Link OS), l'interface se règle sur la taille de l'écran : rien ici ne la change.

use crate::hdr::WlProbe;

/// SDL prend Wayland quand un écran est agrandi par le bureau : X11 n'y a ni l'échelle ni, selon le bureau, les pixels réels.
pub fn want_wayland(probe: &WlProbe, video_env: Option<&str>, gamescope: bool, link_os: bool) -> bool {
    video_env.is_none() && !gamescope && !link_os && probe.outputs.iter().any(|o| o.scale > 1)
}

/// Les pixels réels d'un écran de SDL sous Wayland : ceux de la sortie à sa place, sinon ce que SDL en dit.
pub fn pixels(probe: Option<&WlProbe>, at: (i32, i32), sdl: (u32, u32)) -> (u32, u32) {
    probe.and_then(|p| p.at(at.0, at.1)).map(|o| o.pixels).filter(|p| p.0 > 0 && p.1 > 0).unwrap_or(sdl)
}

/// Sous X11, pixels par point. `dpi` : `Xft.dpi`, 96 à 100 % ; `text` : la taille de texte du bureau, comptée dans `dpi` et
/// que l'interface suit déjà ; `screen` : l'écran que X11 annonce.
pub fn x11(dpi: Option<f32>, text: f32, probe: Option<&WlProbe>, screen: (u32, u32)) -> f32 {
    let dpi = dpi.map(|d| d / 96.0 / text.max(0.5)).filter(|s| *s >= 1.2);
    let scale = match probe {
        Some(p) => {
            // Le bureau agrandit déjà les fenêtres X11 quand l'écran annoncé n'est pas celui de la sortie.
            let whole = p.outputs.iter().filter(|o| o.pixels == screen).map(|o| o.scale).max().unwrap_or(1).max(1) as f32;
            // Wayland arrondit 150 % à 2 ; `Xft.dpi` dit le reste.
            dpi.filter(|d| *d > whole - 1.0 && *d < whole).unwrap_or(whole)
        }
        None => dpi.unwrap_or(1.0),
    };
    scale.clamp(1.0, 4.0)
}

/// `Xft.dpi` dans les ressources de X11.
pub fn xft_dpi(resources: &str) -> Option<f32> {
    resources.lines().find_map(|l| l.strip_prefix("Xft.dpi:")).and_then(|v| v.trim().parse().ok()).filter(|d: &f32| d.is_finite() && *d > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hdr::WlOutput;

    fn probe(l: &[(i32, (u32, u32), u32)]) -> WlProbe {
        WlProbe { supported: false, outputs: l.iter().map(|(x, pixels, scale)| WlOutput { x: *x, pixels: *pixels, scale: *scale, ..WlOutput::default() }).collect() }
    }

    #[test]
    fn wayland_des_qu_un_ecran_est_agrandi() {
        let p = probe(&[(0, (1920, 1080), 1), (1920, (3840, 2400), 2)]);
        assert!(want_wayland(&p, None, false, false));
        assert!(!want_wayland(&p, Some("x11"), false, false), "choix à la main");
        assert!(!want_wayland(&p, None, true, false) && !want_wayland(&p, None, false, true), "Steam Deck, Link OS");
        assert!(!want_wayland(&probe(&[(0, (3840, 2160), 1)]), None, false, false), "4K à 100 %");
    }

    #[test]
    fn les_pixels_reels_de_chaque_ecran() {
        let p = probe(&[(0, (3840, 2400), 2), (1920, (2560, 1440), 1)]);
        assert_eq!(pixels(Some(&p), (0, 0), (1920, 1200)), (3840, 2400));
        assert_eq!(pixels(Some(&p), (1920, 0), (2560, 1440)), (2560, 1440));
        assert_eq!(pixels(Some(&p), (7, 7), (800, 600)), (800, 600), "inconnu : ce que dit SDL");
        assert_eq!(pixels(None, (0, 0), (800, 600)), (800, 600));
    }

    #[test]
    fn x11_a_l_echelle_du_bureau() {
        let (p, s) = (probe(&[(0, (3840, 2400), 2)]), (3840, 2400));
        assert_eq!(x11(None, 1.0, Some(&p), s), 2.0, "COSMIC : pas de Xft.dpi");
        assert_eq!(x11(Some(192.0), 1.0, Some(&p), s), 2.0);
        assert_eq!(x11(Some(144.0), 1.0, Some(&p), s), 1.5, "150 %");
        assert_eq!(x11(Some(96.0), 1.0, Some(&p), (1920, 1200)), 1.0, "déjà agrandie par le bureau");
        // Sans Wayland : Xft.dpi seul, sans la taille de texte que l'interface suit déjà.
        assert_eq!(x11(Some(192.0), 1.0, None, s), 2.0);
        assert_eq!(x11(Some(120.0), 1.25, None, s), 1.0);
        assert_eq!((x11(Some(102.0), 1.0, None, s), x11(None, 1.0, None, s)), (1.0, 1.0));
        assert_eq!(x11(Some(96.0), 1.0, Some(&probe(&[(0, (3840, 2160), 1)])), (3840, 2160)), 1.0, "4K à 100 %");
    }

    #[test]
    fn xft_dpi_se_lit() {
        assert_eq!(xft_dpi("Xcursor.size:\t48\nXft.dpi:\t192\n"), Some(192.0));
        assert_eq!((xft_dpi("Xft.hinting: 1"), xft_dpi("Xft.dpi: rien")), (None, None));
    }
}
