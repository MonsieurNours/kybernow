//! Icônes au trait (grille de 24, comme Phosphor et les maquettes), décrites
//! par de courts chemins SVG (M, L, H, V, C, Q, Z, en absolu ou en relatif) et
//! des cercles.

use tiny_skia::{Path, PathBuilder};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// Clavier, Ethernet, télécommande, USB : dessinés par les captures (`--preview`) seulement pour l'instant.
#[cfg_attr(feature = "device", allow(dead_code))]
pub enum Icon {
    Play,
    Monitor,
    Speaker,
    Pointer,
    Gamepad,
    Keyboard,
    Keys,
    Chart,
    Image,
    Logout,
    Plus,
    Info,
    Back,
    Dots,
    Wifi,
    Ethernet,
    Check,
    Power,
    Gear,
    Remote,
    Usb,
    Refresh,
    Close,
    /// Partager : trois points reliés (KyberNow Share).
    Share,
    /// Prêter l'ordinateur : une clé (KyberNow Share, prêt).
    Lend,
    /// Enregistrer la session : un rond plein.
    Record,
    /// Regarder (droit « Regarder » d'un compte) : un œil.
    Eye,
    /// Le profil Auto : la baguette (étincelles, « sparkles »).
    Sparkles,
    /// Accueil et compte KyberNow : une personne (le compte), le globe (hors de chez vous), les appareils, deux
    /// personnes (partager et prêter), les curseurs (vos réglages).
    Person,
    Globe,
    Devices,
    People,
    Sliders,
    /// « Raccourcis » : un point d'interrogation dans un rond (docs/link-ui.md, « Raccourcis »).
    Help,
}

impl Icon {
    fn spec(self) -> (&'static [&'static str], &'static [(f32, f32, f32)], &'static [(f32, f32, f32)]) {
        // (chemins au trait, cercles au trait (cx, cy, r), points pleins)
        match self {
            Icon::Play => (&["M7 4 L19 12 L7 20 Z"], &[], &[]),
            Icon::Monitor => (&["M5 5 H19 Q21 5 21 7 V15 Q21 17 19 17 H5 Q3 17 3 15 V7 Q3 5 5 5 Z", "M8 21 H16", "M12 17 V21"], &[], &[]),
            Icon::Speaker => (&["M4 9 H8 L13 5 V19 L8 15 H4 Z", "M16 9 Q18 12 16 15", "M18.5 6.5 Q23 12 18.5 17.5"], &[], &[]),
            Icon::Pointer => (&["M5 3 L17 12 L11 13 L14 20 L11.5 21 L8.5 14 L5 18 Z"], &[], &[]),
            Icon::Gamepad => (
                &["M6 9 H18 Q21 9 21 12 L20 17 Q19.5 19.3 16.5 17.8 L14.5 15 H9.5 L7.5 17.8 Q4.5 19.3 4 17 L3 12 Q3 9 6 9 Z", "M8 11 V14", "M6.5 12.5 H9.5"],
                &[],
                &[(15.5, 11.5, 0.9), (17.5, 13.5, 0.9)],
            ),
            Icon::Keyboard => (&["M4 6 H20 Q22 6 22 8 V16 Q22 18 20 18 H4 Q2 18 2 16 V8 Q2 6 4 6 Z", "M7 14 H17"], &[], &[(6.0, 10.0, 0.8), (10.0, 10.0, 0.8), (14.0, 10.0, 0.8), (18.0, 10.0, 0.8)]),
            Icon::Keys => (&["M5 4 H19 Q21 4 21 6 V18 Q21 20 19 20 H5 Q3 20 3 18 V6 Q3 4 5 4 Z", "M7 9 H9", "M11 9 H13", "M15 9 H17", "M7 13 H17"], &[], &[]),
            Icon::Chart => (&["M3 20 H21", "M6 16 V11", "M11 16 V7", "M16 16 V8", "M20 16 V13"], &[], &[]),
            Icon::Image => (&["M12 3 V6", "M12 18 V21", "M3 12 H6", "M18 12 H21"], &[(12.0, 12.0, 4.0)], &[]),
            Icon::Logout => (&["M10 4 H5 Q4 4 4 5 V19 Q4 20 5 20 H10", "M15 8 L19 12 L15 16", "M19 12 H9"], &[], &[]),
            Icon::Plus => (&["M12 5 V19", "M5 12 H19"], &[], &[]),
            Icon::Info => (&["M11 12 H12 V17 H13"], &[(12.0, 12.0, 9.0)], &[(12.0, 8.0, 1.0)]),
            Icon::Back => (&["M9 14 L4 9 L9 4", "M4 9 H15 Q20 9 20 14 Q20 19 15 19 H12"], &[], &[]),
            Icon::Dots => (&[], &[], &[(5.0, 12.0, 1.6), (12.0, 12.0, 1.6), (19.0, 12.0, 1.6)]),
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
            Icon::Share => (&["M8.4 10.8 L15.6 6.4", "M8.4 13.2 L15.6 17.6"], &[(6.0, 12.0, 2.6), (18.0, 5.2, 2.6), (18.0, 18.8, 2.6)], &[]),
            Icon::Record => (&[], &[], &[(12.0, 12.0, 6.0)]),
            Icon::Lend => (&["M11.5 12 H21", "M18 12 V15.5", "M14.8 12 V14.5"], &[(7.5, 12.0, 4.0)], &[]),
            Icon::Eye => (&["M2 12 Q12 3 22 12 Q12 21 2 12 Z"], &[(12.0, 12.0, 3.2)], &[]),
            Icon::Sparkles => (&["M11 4 Q11.8 11.2 19 12 Q11.8 12.8 11 20 Q10.2 12.8 3 12 Q10.2 11.2 11 4 Z", "M18.5 2.5 V7.5", "M16 5 H21", "M19 17 V21", "M17 19 H21"], &[], &[]),
            Icon::Person => (&["M4 21 Q5 14.5 12 14.5 Q19 14.5 20 21"], &[(12.0, 8.0, 4.0)], &[]),
            Icon::Globe => (&["M3 12 H21", "M12 3 Q16.5 12 12 21", "M12 3 Q7.5 12 12 21"], &[(12.0, 12.0, 9.0)], &[]),
            Icon::Devices => (&["M3 5 H15 V14 H3 Z", "M6 18 H12", "M9 14 V18", "M17 8 H21.5 V20 H17 Z"], &[], &[]),
            Icon::People => (&["M2.5 20 Q4 14.5 9 14.5 Q14 14.5 15.5 20", "M17 14.5 Q20.5 15 21.5 19"], &[(9.0, 8.0, 3.5), (17.5, 9.0, 2.5)], &[]),
            Icon::Sliders => (&["M4 7 H14", "M18 7 H20", "M4 17 H10", "M14 17 H20"], &[(16.0, 7.0, 2.0), (12.0, 17.0, 2.0)], &[]),
            Icon::Help => (&["M9.3 9.4 Q9.3 6.8 12 6.8 Q14.7 6.8 14.7 9.2 Q14.7 10.9 12.9 11.7 Q12 12.1 12 13.4 V13.9"], &[(12.0, 12.0, 9.0)], &[(12.0, 17.1, 1.1)]),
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
