//! L'échelle du bureau (150 %, 200 %…) : combien de pixels font un point de l'interface, et les pixels réels d'un écran.
//!
//! Sous Wayland, SDL compte en points : la fenêtre et le rendu donnent l'échelle, et la sortie de Wayland les pixels réels.
//! Sous X11, tout est en pixels : l'échelle vient des sorties de Wayland derrière Xwayland, ou de `Xft.dpi`. Sous gamescope
//! et sans bureau (Link OS), l'interface se règle sur la taille de l'écran : rien ici ne la change.

use crate::hdr::WlProbe;

/// Où l'interface est au point du bureau : une fenêtre de bureau. Le salon et la console portable se règlent sur la taille de
/// l'écran ; sur un Raspberry Pi, un rendu deux fois plus grand coûterait trop : rien n'y change.
pub fn follows(desktop: bool, gamescope: bool, link_os: bool, pi: bool) -> bool {
    desktop && !gamescope && !link_os && !pi
}

/// SDL prend Wayland quand un écran est agrandi par le bureau : X11 n'y a ni l'échelle ni, selon le bureau, les pixels réels.
pub fn want_wayland(probe: &WlProbe, video_env: Option<&str>, follows: bool) -> bool {
    video_env.is_none() && follows && probe.outputs.iter().any(|o| o.scale > 1)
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

/// Un axe de l'image dans la fenêtre : sa place et sa longueur en pixels du rendu, la longueur de la fenêtre en points, les
/// pixels par point, et la longueur de l'écran de l'ordinateur.
#[derive(Clone, Copy, Debug)]
pub struct Axis {
    pub at: i32,
    pub len: i32,
    pub window: i32,
    pub density: f32,
    pub host: u32,
}

impl Axis {
    /// La souris, que SDL donne en points entiers : le premier point de l'image tombe sur le premier pixel de l'ordinateur, le
    /// dernier sur le dernier. Sans cela, à 200 %, le bord droit et le bas ne s'atteignent pas.
    pub fn mouse(self, v: i32) -> i16 {
        let d = f64::from(self.density.max(0.01));
        let first = f64::from(self.at) / d;
        // Le dernier point entier de l'image, celui de la fenêtre au plus.
        let last = (f64::from(self.at + self.len) / d - 1.0).min(f64::from(self.window - 1)).max(first + 1.0);
        let top = f64::from(self.host.max(1) - 1);
        ((f64::from(v) - first) / (last - first) * top).round().clamp(0.0, top) as i16
    }

    /// Le stylet, avec ses décimales : le pixel de l'ordinateur sous la pointe.
    pub fn pen(self, v: f32) -> i16 {
        let px = f64::from(v) * f64::from(self.density) - f64::from(self.at);
        (px / f64::from(self.len.max(1)) * f64::from(self.host)).clamp(0.0, f64::from(self.host.max(1) - 1)) as i16
    }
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
        assert!(want_wayland(&p, None, true));
        assert!(!want_wayland(&p, Some("x11"), true), "choix à la main");
        assert!(!want_wayland(&p, None, false));
        assert!(!want_wayland(&probe(&[(0, (3840, 2160), 1)]), None, true), "4K à 100 %");
        // Le bureau d'un ordinateur, et lui seul.
        assert!(follows(true, false, false, false));
        assert!(!follows(false, false, false, false), "salon, console portable");
        assert!(!follows(true, true, false, false) && !follows(true, false, true, false) && !follows(true, false, false, true), "Steam Deck, Link OS, Raspberry Pi");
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

    /// Un axe plein : toute la fenêtre est l'image.
    fn full(pixels: i32, density: f32, host: u32) -> Axis {
        Axis { at: 0, len: pixels, window: (pixels as f32 / density).round() as i32, density, host }
    }

    #[test]
    fn la_souris_touche_les_quatre_bords() {
        for (w, h) in [(3840, 2400), (3840, 2160), (2560, 1440)] {
            for density in [1.0, 1.25, 1.5, 2.0] {
                for (pixels, host) in [(w, w as u32), (h, h as u32), (w, 1920), (w, 7680)] {
                    let a = full(pixels, density, host);
                    assert_eq!((a.mouse(0), a.mouse(a.window - 1)), (0, host as i16 - 1), "{pixels} px à {density}, ordinateur {host}");
                    // Jamais en arrière, et aucun saut plus grand qu'un point.
                    let step = (host as f32 / a.window as f32).ceil() as i16 + 1;
                    assert!((1..a.window).all(|v| (0..=step).contains(&(a.mouse(v) - a.mouse(v - 1)))));
                }
            }
        }
        // À 100 %, un point est un pixel : rien ne bouge.
        let a = full(1920, 1.0, 1920);
        assert!((0..1920).all(|v| a.mouse(v) == v as i16));
    }

    #[test]
    fn les_bandes_noires_gardent_les_bords() {
        for density in [1.0, 1.5, 2.0] {
            // Une image 16:9 dans une fenêtre 16:10 : 120 pixels noirs en haut et en bas.
            let a = Axis { at: 120, len: 2160, window: (2400.0 / density) as i32, density, host: 2160 };
            let (top, end) = ((120.0 / density) as i32, (2280.0 / density) as i32 - 1);
            assert_eq!((a.mouse(top), a.mouse(end), a.mouse(0), a.mouse(a.window - 1)), (0, 2159, 0, 2159), "{density}");
        }
    }

    #[test]
    fn le_stylet_garde_ses_decimales() {
        for density in [1.0, 1.5, 2.0] {
            let a = full(3840, density, 3840);
            // Chaque pixel de l'écran se vise, un par un.
            assert!((0..3840).all(|px| a.pen((px as f32 + 0.5) / density) == px as i16), "{density}");
            assert_eq!((a.pen(-1.0), a.pen(a.window as f32)), (0, 3839));
        }
    }

    #[test]
    fn xft_dpi_se_lit() {
        assert_eq!(xft_dpi("Xcursor.size:\t48\nXft.dpi:\t192\n"), Some(192.0));
        assert_eq!((xft_dpi("Xft.hinting: 1"), xft_dpi("Xft.dpi: rien")), (None, None));
    }
}
