//! Ce que l'app trace dans l'image d'une session, sous ses fenêtres : le verre des commandes (l'image floutée
//! juste dessous, que la page teinte), les témoins et les trois chiffres épinglés. Rien au-dessus de l'image
//! barre fermée : pas de fenêtre en plus à composer, donc pas de retard (docs/link-ui.md, « La session »).
//!
//! La page dessine les témoins une fois, avec ses polices, quand ils changent ; ici, ce ne sont que des images
//! posées à leur place. Le fil de l'image lit cet état à chaque tracé (`Slot`), sans jamais attendre la page.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::sync::Locked;

/// Le coin de l'image d'où se mesure la place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner {
    TopLeft,
    BottomRight,
}

/// Une image posée telle quelle : pixels RVBA déjà multipliés par leur opacité.
#[derive(Debug)]
pub struct Layer {
    pub corner: Corner,
    /// Marges au coin, en pixels.
    pub margin: (i32, i32),
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Layer {
    pub fn new(corner: Corner, margin: (i32, i32), width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && width <= 4096 && height <= 1024 && pixels.len() == width as usize * height as usize * 4).then_some(Self { corner, margin, width, height, pixels })
    }

    /// Son coin haut gauche dans une image de cette taille ; rien si elle n'y tient pas.
    pub fn place(&self, (w, h): (u32, u32)) -> Option<(i32, i32)> {
        let (x, y) = match self.corner {
            Corner::TopLeft => self.margin,
            Corner::BottomRight => (w as i32 - self.width as i32 - self.margin.0, h as i32 - self.height as i32 - self.margin.1),
        };
        (x >= 0 && y >= 0 && x + self.width as i32 <= w as i32 && y + self.height as i32 <= h as i32).then_some((x, y))
    }
}

/// Une surface de verre : l'image y est floutée. Pixels de la fenêtre.
#[derive(Clone, Copy, PartialEq, Debug, serde::Deserialize)]
pub struct Glass {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Coin bas droit coupé à 45°.
    pub cut: f32,
    /// Rayons des coins : haut gauche, haut droit, bas droit, bas gauche.
    pub radii: [f32; 4],
}

#[derive(Default, Debug)]
pub struct Overlay {
    pub glass: Vec<Glass>,
    /// Flou du verre, en pixels (écart type).
    pub blur: f32,
    pub signs: Option<Arc<Layer>>,
    pub pinned: Option<Arc<Layer>>,
}

impl Overlay {
    pub fn is_empty(&self) -> bool {
        self.glass.is_empty() && self.signs.is_none() && self.pinned.is_none()
    }

    pub fn layers(&self) -> impl Iterator<Item = &Arc<Layer>> {
        self.signs.iter().chain(self.pinned.iter())
    }
}

/// La case partagée par la fenêtre (qui écrit) et le fil de l'image (qui lit).
#[derive(Default, Debug)]
pub struct Slot {
    now: Mutex<Arc<Overlay>>,
    turn: AtomicU64,
}

impl Slot {
    /// Change d'un coup ce que l'image montre ; `false` si rien n'a changé.
    pub fn change(&self, f: impl FnOnce(&Overlay) -> Option<Overlay>) -> bool {
        let mut now = self.now.locked();
        let Some(next) = f(&now) else { return false };
        *now = Arc::new(next);
        self.turn.fetch_add(1, Ordering::Release);
        true
    }

    pub fn set_glass(&self, glass: Vec<Glass>, blur: f32) -> bool {
        self.change(|o| (o.glass != glass || (o.blur != blur && !glass.is_empty())).then(|| Overlay { glass, blur, signs: o.signs.clone(), pinned: o.pinned.clone() }))
    }

    pub fn set_layers(&self, signs: Option<Arc<Layer>>, pinned: Option<Arc<Layer>>) -> bool {
        self.change(|o| Some(Overlay { glass: o.glass.clone(), blur: o.blur, signs, pinned }))
    }

    /// Le numéro de l'état : il change avec lui.
    pub fn turn(&self) -> u64 {
        self.turn.load(Ordering::Acquire)
    }

    pub fn get(&self) -> Arc<Overlay> {
        self.now.locked().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(corner: Corner) -> Layer {
        Layer::new(corner, (14, 12), 100, 40, vec![0; 16_000]).unwrap()
    }

    #[test]
    fn une_image_se_pose_a_son_coin() {
        assert_eq!(layer(Corner::TopLeft).place((1920, 1080)), Some((14, 12)));
        assert_eq!(layer(Corner::BottomRight).place((1920, 1080)), Some((1920 - 114, 1080 - 52)));
        assert_eq!(layer(Corner::BottomRight).place((110, 1080)), None, "trop étroit : elle ne déborde pas");
        assert!(Layer::new(Corner::TopLeft, (0, 0), 10, 10, vec![0; 3]).is_none(), "pixels incomplets");
    }

    #[test]
    fn la_case_ne_change_que_pour_du_neuf() {
        let slot = Slot::default();
        let glass = Glass { x: 0.0, y: 0.0, width: 10.0, height: 10.0, cut: 2.0, radii: [0.0; 4] };
        assert!(slot.set_glass(vec![glass], 26.0));
        let turn = slot.turn();
        assert!(!slot.set_glass(vec![glass], 26.0), "le même verre ne redessine rien");
        assert_eq!(slot.turn(), turn);
        assert!(slot.set_layers(Some(Arc::new(layer(Corner::TopLeft))), None));
        assert_eq!(slot.get().glass.len(), 1, "les témoins ne touchent pas au verre");
        assert!(slot.set_glass(Vec::new(), 0.0));
        assert!(!slot.get().is_empty());
    }
}
