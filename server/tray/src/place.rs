//! Où poser le panneau de Windows : contre la barre des tâches, du côté de
//! l'horloge. Rectangles : gauche, haut, droite, bas.

/// Le bord de l'écran (gauche, haut, droite, bas) que la barre des tâches retire
/// à la place de travail. Barre masquée : en bas.
pub fn edge(all: [i32; 4], work: [i32; 4]) -> &'static str {
    if work[1] > all[1] {
        "top"
    } else if work[0] > all[0] {
        "left"
    } else if work[2] < all[2] {
        "right"
    } else {
        "bottom"
    }
}

/// Le coin de la fenêtre, contre la barre et du côté de l'horloge.
pub fn corner(edge: &str, work: [i32; 4], (w, h): (i32, i32)) -> (i32, i32) {
    (if edge == "left" { work[0] } else { work[2] - w }, if edge == "top" { work[1] } else { work[3] - h })
}

#[cfg(test)]
mod tests {
    use super::{corner, edge};

    /// La barre de chaque côté (Windows 10), sur un écran à gauche du principal :
    /// le panneau la touche, du côté de l'horloge, sans jamais sortir.
    #[test]
    fn contre_la_barre_des_quatre_cotes() {
        let all = [-1920, 0, 0, 1080];
        for (work, side, at) in [
            ([-1920, 0, 0, 1032], "bottom", (-400, 532)),
            ([-1920, 48, 0, 1080], "top", (-400, 48)),
            ([-1858, 0, 0, 1080], "left", (-1858, 580)),
            ([-1920, 0, -62, 1080], "right", (-462, 580)),
            (all, "bottom", (-400, 580)),
        ] {
            assert_eq!(edge(all, work), side);
            assert_eq!(corner(side, work, (400, 500)), at, "{side}");
        }
    }
}
