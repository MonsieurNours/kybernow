//! Icônes au trait (grille de 24, comme Phosphor et les maquettes), décrites
//! par de courts chemins SVG (M, L, H, V, C, Q, Z, en absolu ou en relatif) et
//! des cercles.

use tiny_skia::{Path, PathBuilder};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Monitor,
    Speaker,
    /// La caméra de l'appareil (allumée, barrée).
    Camera,
    CameraOff,
    Gamepad,
    Keyboard,
    Keys,
    Chart,
    Plus,
    Back,
    Wifi,
    Ethernet,
    Check,
    Power,
    Gear,
    Remote,
    Usb,
    Refresh,
    Close,
    Square,
    Minus,
    Mouse,
    Fullscreen,
    Battery,
    /// Partager : trois points reliés (KyberNow Share).
    Share,
    /// Prêter l'ordinateur : une clé (KyberNow Share, prêt).
    Lend,
    /// Enregistrer la session : un rond plein.
    Record,
    /// Regarder (droit « Regarder » d'un compte) : un œil.
    Eye,
    /// Le profil Auto : des étincelles (sparkles), comme la baguette des autres apps.
    Sparkles,
    /// Compte KyberNow (bouton du compte) : une personne.
    Person,
    /// Accueil, écran 2 : hors de chez vous (un globe), tous vos appareils, partager et prêter (deux personnes), vos
    /// réglages (des curseurs).
    Globe,
    Devices,
    People,
    Sliders,
    /// « Micro » : un micro ; barré, coupé.
    Mic,
    MicOff,
    /// Souris des jeux : un viseur (la souris du bureau est `Mouse`).
    Crosshair,
    /// « Presse-papiers » : une planchette.
    Clipboard,
    /// « Plus » : trois points (barre étroite).
    More,
    /// Les profils dans la colonne du bouton flottant (docs/link-ui.md) : texte (Bureau), éclair (Max).
    Text,
    Bolt,
    /// « Raccourcis » : un point d'interrogation dans un rond (docs/link-ui.md, « Raccourcis »).
    Help,
}

impl Icon {
    fn spec(self) -> (&'static [&'static str], &'static [(f32, f32, f32)], &'static [(f32, f32, f32)]) {
        // (chemins au trait, cercles au trait (cx, cy, r), points pleins)
        match self {
            Icon::Monitor => (&["M5 5 H19 Q21 5 21 7 V15 Q21 17 19 17 H5 Q3 17 3 15 V7 Q3 5 5 5 Z", "M8 21 H16", "M12 17 V21"], &[], &[]),
            Icon::Speaker => (&["M4 9 H8 L13 5 V19 L8 15 H4 Z", "M16 9 Q18 12 16 15", "M18.5 6.5 Q23 12 18.5 17.5"], &[], &[]),
            Icon::Camera => (&["M3 7 H15 L16 8 V16 L15 17 H3 L2 16 V8 Z", "M16 10.5 L21 7.5 V16.5 L16 13.5"], &[], &[]),
            Icon::CameraOff => (&["M3 7 H15 L16 8 V16 L15 17 H3 L2 16 V8 Z", "M16 10.5 L21 7.5 V16.5 L16 13.5", "M3 3 L21 21"], &[], &[]),
            Icon::Gamepad => (
                &["M6 9 H18 Q21 9 21 12 L20 17 Q19.5 19.3 16.5 17.8 L14.5 15 H9.5 L7.5 17.8 Q4.5 19.3 4 17 L3 12 Q3 9 6 9 Z", "M8 11 V14", "M6.5 12.5 H9.5"],
                &[],
                &[(15.5, 11.5, 0.9), (17.5, 13.5, 0.9)],
            ),
            Icon::Keyboard => (&["M4 6 H20 Q22 6 22 8 V16 Q22 18 20 18 H4 Q2 18 2 16 V8 Q2 6 4 6 Z", "M7 14 H17"], &[], &[(6.0, 10.0, 0.8), (10.0, 10.0, 0.8), (14.0, 10.0, 0.8), (18.0, 10.0, 0.8)]),
            Icon::Keys => (&["M5 4 H19 Q21 4 21 6 V18 Q21 20 19 20 H5 Q3 20 3 18 V6 Q3 4 5 4 Z", "M7 9 H9", "M11 9 H13", "M15 9 H17", "M7 13 H17"], &[], &[]),
            Icon::Chart => (&["M3 20 H21", "M6 16 V11", "M11 16 V7", "M16 16 V8", "M20 16 V13"], &[], &[]),
            Icon::Plus => (&["M12 5 V19", "M5 12 H19"], &[], &[]),
            Icon::Back => (&["M9 14 L4 9 L9 4", "M4 9 H15 Q20 9 20 14 Q20 19 15 19 H12"], &[], &[]),
            Icon::Wifi => (&["M2 9 Q12 0 22 9", "M5.5 12.5 Q12 6.5 18.5 12.5", "M9 16 Q12 13.5 15 16"], &[], &[(12.0, 19.5, 1.3)]),
            Icon::Ethernet => (&["M5 4 H19 Q20 4 20 5 V15 Q20 16 19 16 H5 Q4 16 4 15 V5 Q4 4 5 4 Z", "M8 16 V20 H16 V16", "M8 8 V11", "M11 8 V11", "M13 8 V11", "M16 8 V11"], &[], &[]),
            Icon::Check => (&["M5 12.5 L10 17 L19 7"], &[], &[]),
            Icon::Power => (&["M12 3 V11", "M7 6.5 Q3 10 4.5 15 Q6.5 20.5 12 20.5 Q17.5 20.5 19.5 15 Q21 10 17 6.5"], &[], &[]),
            // Une roue crantée à six dents (style Phosphor « gear-six ») et son moyeu ; un cercle et des rayons se
            // lisaient comme un soleil (retour du 03/12/2026).
            Icon::Gear => (&["M9.78 4.73 L10.09 2.18 L13.91 2.18 L14.22 4.73 Q15.90 5.25 17.18 6.44 L19.55 5.44 L21.46 8.74 L19.41 10.29 Q19.80 12.00 19.41 13.71 L21.46 15.26 L19.55 18.56 L17.18 17.56 Q15.90 18.75 14.22 19.27 L13.91 21.82 L10.09 21.82 L9.78 19.27 Q8.10 18.75 6.82 17.56 L4.45 18.56 L2.54 15.26 L4.59 13.71 Q4.20 12.00 4.59 10.29 L2.54 8.74 L4.45 5.44 L6.82 6.44 Q8.10 5.25 9.78 4.73 Z"], &[(12.0, 12.0, 3.2)], &[]),
            Icon::Remote => (&["M9.5 2 H14.5 Q17 2 17 4.5 V19.5 Q17 22 14.5 22 H9.5 Q7 22 7 19.5 V4.5 Q7 2 9.5 2 Z", "M10 14 H14", "M10 17 H14"], &[(12.0, 8.0, 2.0)], &[]),
            Icon::Usb => (&["M12 3 V18", "M9 6 L12 3 L15 6", "M12 14 L7 11 V9", "M12 12 L17 9 V7"], &[(12.0, 19.5, 1.8)], &[]),
            Icon::Refresh => (&["M20 11 Q19 5 12.5 4.5 Q7 4.5 5 9", "M4 13 Q5 19 11.5 19.5 Q17 19.5 19 15", "M20 5 V11 H14", "M4 19 V13 H10"], &[], &[]),
            Icon::Close => (&["M6 6 L18 18", "M18 6 L6 18"], &[], &[]),
            Icon::Square => (&["M6.5 6.5 H17.5 V17.5 H6.5 Z"], &[], &[]),
            Icon::Minus => (&["M5 12.5 H19"], &[], &[]),
            Icon::Mouse => (&["M12 3 Q17 3 17 8 V16 Q17 21 12 21 Q7 21 7 16 V8 Q7 3 12 3 Z", "M12 3 V9"], &[], &[]),
            Icon::Fullscreen => (&["M4 9 V4 H9", "M20 9 V4 H15", "M4 15 V20 H9", "M20 15 V20 H15"], &[], &[]),
            Icon::Battery => (&["M3 8 H18 Q19 8 19 9 V15 Q19 16 18 16 H3 Q2 16 2 15 V9 Q2 8 3 8 Z", "M21 10.5 V13.5"], &[], &[]),
            Icon::Share => (&["M8.4 10.8 L15.6 6.4", "M8.4 13.2 L15.6 17.6"], &[(6.0, 12.0, 2.6), (18.0, 5.2, 2.6), (18.0, 18.8, 2.6)], &[]),
            Icon::Sparkles => (&["M10 3.5 Q10.8 9.2 16.5 10 Q10.8 10.8 10 16.5 Q9.2 10.8 3.5 10 Q9.2 9.2 10 3.5 Z", "M18 14 V20", "M15 17 H21"], &[], &[(18.5, 5.0, 1.1)]),
            Icon::Record => (&[], &[], &[(12.0, 12.0, 6.0)]),
            Icon::Crosshair => (&["M12 2.5 V7", "M12 17 V21.5", "M2.5 12 H7", "M17 12 H21.5"], &[(12.0, 12.0, 6.5)], &[(12.0, 12.0, 1.2)]),
            Icon::Clipboard => (&["M9 4.5 H6.5 Q5 4.5 5 6 V19.5 Q5 21 6.5 21 H17.5 Q19 21 19 19.5 V6 Q19 4.5 17.5 4.5 H15", "M9.5 3 H14.5 Q15 3 15 3.5 V5.5 Q15 6 14.5 6 H9.5 Q9 6 9 5.5 V3.5 Q9 3 9.5 3 Z", "M8.5 11 H15.5", "M8.5 15 H13.5"], &[], &[]),
            Icon::More => (&[], &[], &[(5.5, 12.0, 1.6), (12.0, 12.0, 1.6), (18.5, 12.0, 1.6)]),
            Icon::Text => (&["M4 6 H20", "M4 10 H20", "M4 14 H20", "M4 18 H13"], &[], &[]),
            Icon::Bolt => (&["M13.5 2.5 L4.5 13.5 H11.5 L10.5 21.5 L19.5 10.5 H12.5 Z"], &[], &[]),
            Icon::Eye => (&["M2 12 Q12 3 22 12 Q12 21 2 12 Z"], &[(12.0, 12.0, 3.2)], &[]),
            Icon::Lend => (&["M11.5 12 H21", "M18 12 V15.5", "M14.8 12 V14.5"], &[(7.5, 12.0, 4.0)], &[]),
            Icon::Person => (&["M4 21 Q5 15 12 15 Q19 15 20 21"], &[(12.0, 8.0, 4.0)], &[]),
            Icon::Globe => (&["M3 12 H21", "M12 3 Q16 7.5 16 12 Q16 16.5 12 21", "M12 3 Q8 7.5 8 12 Q8 16.5 12 21"], &[(12.0, 12.0, 9.0)], &[]),
            Icon::Devices => (&["M4 4 H14 Q16 4 16 6 V12 Q16 14 14 14 H4 Q2 14 2 12 V6 Q2 4 4 4 Z", "M6 18 H12", "M9 14 V18", "M18.5 8 H20.5 Q22 8 22 9.5 V18.5 Q22 20 20.5 20 H18.5 Q17 20 17 18.5 V9.5 Q17 8 18.5 8 Z"], &[], &[]),
            Icon::People => (&["M2.5 20 Q3.5 14.5 9 14.5 Q14.5 14.5 15.5 20", "M17 14.5 Q20.5 15 21.5 19"], &[(9.0, 8.0, 3.5), (17.5, 9.0, 2.5)], &[]),
            Icon::Sliders => (&["M4 7 H14", "M18 7 H20", "M4 17 H10", "M14 17 H20"], &[(16.0, 7.0, 2.0), (12.0, 17.0, 2.0)], &[]),
            Icon::Help => (&["M9.3 9.4 Q9.3 6.8 12 6.8 Q14.7 6.8 14.7 9.2 Q14.7 10.9 12.9 11.7 Q12 12.1 12 13.4 V13.9"], &[(12.0, 12.0, 9.0)], &[(12.0, 17.1, 1.1)]),
            Icon::Mic => (&["M12 3 Q15 3 15 6 V11 Q15 14 12 14 Q9 14 9 11 V6 Q9 3 12 3 Z", "M5.5 11 Q5.5 17.5 12 17.5 Q18.5 17.5 18.5 11", "M12 17.5 V21", "M8.5 21 H15.5"], &[], &[]),
            Icon::MicOff => (&["M12 3 Q15 3 15 6 V11 Q15 14 12 14 Q9 14 9 11 V6 Q9 3 12 3 Z", "M5.5 11 Q5.5 17.5 12 17.5 Q18.5 17.5 18.5 11", "M12 17.5 V21", "M8.5 21 H15.5", "M4 4 L20 20"], &[], &[]),
        }
    }

    pub fn strokes(self) -> Vec<Path> {
        let (paths, circles, _) = self.spec();
        let mut out: Vec<Path> = paths.iter().filter_map(|d| parse(d)).collect();
        out.extend(circles.iter().filter_map(|&(x, y, r)| PathBuilder::from_circle(x, y, r)));
        out
    }

    pub fn fills(self) -> Vec<Path> {
        let (_, _, dots) = self.spec();
        dots.iter().filter_map(|&(x, y, r)| PathBuilder::from_circle(x, y, r)).collect()
    }
}

/// Chemin SVG simple : M L H V C Q Z (et leurs relatifs).
pub fn parse(d: &str) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let tokens = tokenize(d);
    let mut i = 0;
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut cmd = 'M';
    let num = |i: &mut usize| -> Option<f32> {
        match tokens.get(*i) {
            Some(Tok::Num(v)) => {
                *i += 1;
                Some(*v)
            }
            _ => None,
        }
    };
    while i < tokens.len() {
        if let Tok::Cmd(c) = tokens[i] {
            cmd = c;
            i += 1;
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                let (a, b) = (num(&mut i)? + ox, num(&mut i)? + oy);
                pb.move_to(a, b);
                (x, y, sx, sy) = (a, b, a, b);
                cmd = if rel { 'l' } else { 'L' };
            }
            'L' => {
                let (a, b) = (num(&mut i)? + ox, num(&mut i)? + oy);
                pb.line_to(a, b);
                (x, y) = (a, b);
            }
            'H' => {
                let a = num(&mut i)? + ox;
                pb.line_to(a, y);
                x = a;
            }
            'V' => {
                let b = num(&mut i)? + oy;
                pb.line_to(x, b);
                y = b;
            }
            'C' => {
                let (x1, y1, x2, y2, a, b) =
                    (num(&mut i)? + ox, num(&mut i)? + oy, num(&mut i)? + ox, num(&mut i)? + oy, num(&mut i)? + ox, num(&mut i)? + oy);
                pb.cubic_to(x1, y1, x2, y2, a, b);
                (x, y) = (a, b);
            }
            'Q' => {
                let (x1, y1, a, b) = (num(&mut i)? + ox, num(&mut i)? + oy, num(&mut i)? + ox, num(&mut i)? + oy);
                pb.quad_to(x1, y1, a, b);
                (x, y) = (a, b);
            }
            'Z' => {
                pb.close();
                (x, y) = (sx, sy);
                if let Some(Tok::Num(_)) = tokens.get(i) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    pb.finish()
}

enum Tok {
    Cmd(char),
    Num(f32),
}

fn tokenize(d: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<Tok>| {
        if !cur.is_empty() {
            if let Ok(v) = cur.parse() {
                out.push(Tok::Num(v));
            }
            cur.clear();
        }
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            flush(&mut cur, &mut out);
            out.push(Tok::Cmd(c));
        } else if c == ' ' || c == ',' {
            flush(&mut cur, &mut out);
        } else if c == '-' && !cur.is_empty() {
            flush(&mut cur, &mut out);
            cur.push(c);
        } else {
            cur.push(c);
        }
    }
    flush(&mut cur, &mut out);
    out
}
