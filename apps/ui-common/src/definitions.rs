//! Les définitions proposées (docs/link-ui.md, « Définition ») : des hauteurs à la forme de l'écran, la moitié exacte de
//! l'écran quand elle n'y est pas, et celle qui est choisie, même hors liste : elle se montre telle quelle.

use crate::i18n::tr;

/// Plus petite, la moitié d'un écran ne se lit plus.
const LEAST: u32 = 720;

/// Une définition : largeur, hauteur. Largeur 0 : la forme de l'écran ; 0 × 0 : comme cet écran.
pub type Size = (u32, u32);

/// La largeur qui garde la forme de l'écran.
fn width(screen: Size, height: u32) -> u32 {
    (height as u64 * screen.0 as u64 / screen.1.max(1) as u64) as u32 & !1
}

/// Une largeur qui est celle de l'écran à cette hauteur n'est pas une forme à part.
fn plain(screen: Size, (w, h): Size) -> Size {
    if w == width(screen, h) { (0, h) } else { (w, h) }
}

/// La liste, de la plus grande à la plus petite, après « Comme cet écran » ; et le rang de `chosen`.
pub fn choices(heights: &[u32], screen: Size, chosen: Size) -> (Vec<Size>, usize) {
    let mut l: Vec<Size> = heights.iter().filter(|h| **h > 0).map(|h| (0, *h)).collect();
    let half = screen.1 / 2 & !1;
    if half >= LEAST && !heights.contains(&half) { l.push((0, half)) }
    let chosen = if chosen.1 == 0 { (0, 0) } else { plain(screen, chosen) };
    if chosen.1 > 0 && !l.contains(&chosen) { l.push(chosen) }
    l.sort_by_key(|s| std::cmp::Reverse((s.1, s.0)));
    l.insert(0, (0, 0));
    let at = l.iter().position(|s| *s == chosen).unwrap_or(0);
    (l, at)
}

/// Les mêmes pour le panneau d'une session, qui n'a la place que de quatre : les plus petites hauteurs toutes faites s'en
/// vont, jamais la moitié de l'écran ni celle qui est choisie.
pub fn four(heights: &[u32], screen: Size, chosen: Size) -> (Vec<Size>, usize) {
    let (mut l, mut at) = choices(heights, screen, chosen);
    while l.len() > 5 {
        let Some(i) = (1..l.len()).rev().find(|i| *i != at && l[*i].0 == 0 && heights.contains(&l[*i].1)) else { break };
        l.remove(i);
        if i < at { at -= 1 }
    }
    (l, at)
}

/// Ce qui sera demandé, en pixels.
pub fn pixels(screen: Size, (w, h): Size) -> Size {
    match (w, h) { (_, 0) => screen, (0, h) => (width(screen, h), h), s => s }
}

/// « 1200p », « 4K » ; une forme à part se dit en entier.
pub fn label((w, h): Size) -> String {
    match (w, h) { (0, 2160) => "4K".into(), (0, h) => format!("{h}p"), (w, h) => format!("{w} × {h}") }
}

/// « 50 % de cet écran » : la définition, et son nom.
pub fn share(screen: Size, percent: u32) -> (String, Size) {
    let part = |v: u32| (v as u64 * percent as u64 / 100) as u32 & !1;
    (tr("{n} % de cet écran", "{n}% of this display").replace("{n}", &percent.to_string()), (part(screen.0), part(screen.1)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: [u32; 6] = [0, 2160, 1440, 1080, 800, 720];

    #[test]
    fn la_moitie_exacte_d_un_ecran_16_10() {
        let s = (3840, 2400);
        let (l, at) = choices(&H, s, (0, 0));
        assert_eq!((l.iter().map(|x| x.1).collect::<Vec<_>>(), at), (vec![0, 2160, 1440, 1200, 1080, 800, 720], 0));
        assert_eq!((pixels(s, (0, 1200)), label((0, 1200))), ((1920, 1200), "1200p".into()));
        // Choisie au bureau, avec sa largeur : la même ligne.
        assert_eq!(choices(&H, s, (1920, 1200)).1, 3);
        assert_eq!(share(s, 50).1, (1920, 1200));
    }

    #[test]
    fn la_liste_ne_change_pas_ailleurs() {
        // 4K et 1440p en 16:9, la dalle du Steam Deck, un écran 1080p : la moitié y est déjà, ou ne se lirait pas.
        for s in [(3840, 2160), (2560, 1440), (1280, 800), (1920, 1080)] {
            assert_eq!(choices(&H, s, (0, 1080)).0.len(), 6, "{s:?}");
        }
    }

    #[test]
    fn quatre_au_plus_dans_le_panneau() {
        let (h, s) = ([2160, 1440, 1080, 720], (3840, 2400));
        let four = |c| { let (l, at) = four(&h, s, c); (l[1..].iter().map(|x| x.1).collect::<Vec<_>>(), l[at].1) };
        assert_eq!(four((0, 0)), (vec![2160, 1440, 1200, 1080], 0));
        assert_eq!(four((1600, 900)), (vec![2160, 1440, 1200, 900], 900));
        assert_eq!(four((0, 720)), (vec![2160, 1440, 1200, 720], 720));
    }

    #[test]
    fn une_definition_hors_liste_se_montre() {
        let (l, at) = choices(&H, (3840, 2160), (1600, 1000));
        assert_eq!((l[at], label(l[at])), ((1600, 1000), "1600 × 1000".into()));
        let (l, at) = choices(&H, (3840, 2160), (0, 1200));
        assert_eq!(label(l[at]), "1200p");
    }
}
