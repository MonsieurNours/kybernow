//! Les mesures des essais d'interface : chaque texte dessiné est noté (sa place, et ce qu'il aurait dû dire s'il a été
//! coupé par « … »), chaque élément choisissable a son rectangle. [`defauts`] en tire ce qui ne va pas : un texte
//! ou un élément hors de l'écran, un texte coupé, un texte qui sort de son bouton, deux textes ou deux éléments l'un
//! sur l'autre, un texte sous un élément qui n'est pas le sien. Seulement dans les essais.

use std::fmt::Debug;

use crate::app::Rect;

/// Un texte dessiné.
#[derive(Clone, Debug)]
pub struct Texte {
    pub texte: String,
    /// La place et la taille, en pixels.
    pub x0: f32,
    pub x1: f32,
    /// La ligne de base et le corps.
    pub base: f32,
    pub corps: f32,
    /// Le texte entier, quand celui qui est dessiné est coupé par « … ».
    pub entier: Option<String>,
}

impl Texte {
    fn haut(&self) -> f32 {
        self.base - self.corps * 0.72
    }
}

/// Deux intervalles se recouvrent de plus d'un point.
fn croise(a0: f32, a1: f32, b0: f32, b1: f32) -> bool {
    a0 < b1 - 1.0 && b0 < a1 - 1.0
}

fn dans(dedans: &Rect, dehors: &Rect) -> bool {
    dedans.x >= dehors.x - 0.5 && dedans.y >= dehors.y - 0.5 && dedans.x + dedans.w <= dehors.x + dehors.w + 0.5 && dedans.y + dedans.h <= dehors.y + dehors.h + 0.5
}

/// Ce qui ne va pas dans un dessin de `w` × `h` points. Un élément entier dans un autre (les boutons d'une ligne, d'un
/// panneau) n'est pas un chevauchement.
pub fn defauts<T: Debug + PartialEq>(textes: &[Texte], elements: &[(T, Rect)], w: f32, h: f32) -> Vec<String> {
    let mut out = Vec::new();
    for (t, r) in elements {
        if r.x < -0.5 || r.y < -1.5 || r.x + r.w > w + 0.5 || r.y + r.h > h + 0.5 {
            out.push(format!("{t:?} sort de l'écran ({:.0}, {:.0}, {:.0} × {:.0})", r.x, r.y, r.w, r.h));
        }
    }
    for (i, (a, ra)) in elements.iter().enumerate() {
        for (b, rb) in &elements[i + 1..] {
            if a != b && croise(ra.x, ra.x + ra.w, rb.x, rb.x + rb.w) && croise(ra.y, ra.y + ra.h, rb.y, rb.y + rb.h) && !dans(ra, rb) && !dans(rb, ra) {
                out.push(format!("{a:?} et {b:?} se chevauchent"));
            }
        }
    }
    for t in textes {
        if t.x0 < -0.5 || t.x1 > w + 0.5 || t.haut() < -0.5 || t.base > h + 0.5 {
            out.push(format!("« {} » sort de l'écran (de {:.0} à {:.0}, ligne {:.0})", t.texte, t.x0, t.x1, t.base));
        }
        if let Some(e) = &t.entier {
            out.push(format!("« {e} » est coupé : « {} »", t.texte));
        }
        for (cible, r) in elements {
            // Un texte qui touche un élément doit y être en entier.
            if croise(t.x0, t.x1, r.x, r.x + r.w) && croise(t.haut(), t.base, r.y, r.y + r.h) && (t.x0 < r.x - 0.5 || t.x1 > r.x + r.w + 0.5 || t.base > r.y + r.h || t.haut() < r.y - 0.5) {
                out.push(format!("« {} » déborde de {cible:?}", t.texte));
            }
        }
    }
    for (i, a) in textes.iter().enumerate() {
        for b in &textes[i + 1..] {
            if croise(a.x0, a.x1, b.x0, b.x1) && croise(a.haut(), a.base, b.haut(), b.base) {
                out.push(format!("« {} » et « {} » se chevauchent", a.texte, b.texte));
            }
        }
    }
    out
}

thread_local! {
    /// Les défauts des captures faites par cet essai, capture par capture.
    static RELEVES: std::cell::RefCell<Vec<(String, Vec<String>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Note les défauts d'une capture.
pub fn releve<T: Debug + PartialEq>(nom: &str, textes: &[Texte], elements: &[(T, Rect)], w: f32, h: f32) {
    ajoute(nom, defauts(textes, elements, w, h));
}

/// Note d'autres défauts d'une capture.
pub fn ajoute(nom: &str, defauts: Vec<String>) {
    RELEVES.with(|r| r.borrow_mut().push((nom.to_string(), defauts)));
}

/// Les captures notées depuis le dernier appel.
pub fn releves() -> Vec<(String, Vec<String>)> {
    RELEVES.with(|r| std::mem::take(&mut *r.borrow_mut()))
}
