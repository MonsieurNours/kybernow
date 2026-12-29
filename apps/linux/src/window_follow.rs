//! « Comme la fenêtre » (docs/ecran-fenetre.md) : ce que l'app dit au cœur de sa fenêtre, et ce qu'elle montre de ce
//! qu'il propose. La règle est au cœur (`kybernow_core::follow`) : ici, aucune taille ne se décide.

use std::time::Instant;

/// La plus grande taille à prévoir, en pixels, et les pixels par point (1 ou 2), gardés toute la session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Room {
    pub max: (u32, u32),
    pub scale: u32,
}

impl Room {
    /// Le plus grand écran branché, et les pixels par point de la fenêtre ; l'image n'est jamais plus grande que cette place.
    pub fn of(screen: (u32, u32), density: f32, image: (u32, u32)) -> Room {
        Room { max: (screen.0.max(image.0), screen.1.max(image.1)), scale: if density >= 1.5 { 2 } else { 1 } }
    }
    /// « Alléger l'image » : 1080p au plus, à la forme de la fenêtre.
    fn light(self, on: bool) -> Room {
        if on { Room { max: (self.max.0, self.max.1.min(1080)), ..self } } else { self }
    }
}

/// Un appel à la session du cœur, dans l'ordre où il se fait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tell {
    Follow(Option<Room>),
    FullScreen(bool),
    Image(u32, u32),
}

/// La fenêtre telle que le cœur la connaît.
#[derive(Clone, Copy, Debug, Default)]
pub struct Follower {
    room: Option<Room>,
    light: bool,
    full: bool,
    image: (u32, u32),
    /// L'image de l'ouverture, puis la dernière hors du plein écran : celle que l'ordinateur garde.
    windowed: Option<(u32, u32)>,
}

impl Follower {
    /// La session s'ouvre à cette taille, en plein écran ou non.
    pub fn opened(image: (u32, u32)) -> Follower {
        Follower { windowed: Some(image), ..Follower::default() }
    }
    pub fn on(&self) -> bool {
        self.room.is_some()
    }
    pub fn full(&self) -> bool {
        self.full
    }
    pub fn windowed(&self) -> Option<(u32, u32)> {
        self.windowed
    }

    /// Ce qui a changé depuis la dernière fois. `room` : l'écran suit la fenêtre, `None` : il garde sa taille. `image` : la
    /// zone de l'image, en pixels. Linux ne dit ni le début ni la fin du geste : le cœur attend que la fenêtre se pose.
    pub fn tell(&mut self, room: Option<Room>, light: bool, image: (u32, u32), full: bool) -> Vec<Tell> {
        let Some(room) = room else {
            return if std::mem::take(self).on() { vec![Tell::Follow(None)] } else { Vec::new() };
        };
        let old = *self;
        // La place annoncée au début reste, avec son échelle ; un plus grand écran branché ensuite l'agrandit.
        let bigger = old.room.is_some_and(|r| room.max.0 > r.max.0 || room.max.1 > r.max.1);
        let room = old.room.map_or(room, |r| Room { max: (r.max.0.max(room.max.0), r.max.1.max(room.max.1)), ..r });
        *self = Follower { room: Some(room), light, full, image, windowed: if full { old.windowed } else { Some(image) } };
        let mut l = Vec::new();
        if !old.on() || old.light != light || bigger { l.push(Tell::Follow(Some(room.light(light)))) }
        if !old.on() || old.full != full { l.push(Tell::FullScreen(full)) }
        // Au retour du plein écran, la taille se redit même si elle n'a pas changé.
        if !old.on() || old.image != image || old.full && !full { l.push(Tell::Image(image.0, image.1)) }
        l
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// « Adapter l'écran » : un avis qui s'efface, et la commande du panneau Image.
    Offer,
    /// Le changement gêne quelque chose : dix secondes pour répondre, puis la commande du panneau Image.
    Question,
    /// L'ordinateur a gardé sa taille : un avis simple.
    Failed,
}

/// Ce que le cœur propose, demande ou annonce (`FollowNotice`), dans la langue de l'app.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub kind: Kind,
    pub title: String,
    pub text: String,
    /// Celui qui accepte en dernier.
    pub buttons: Vec<String>,
    pub at: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room { max: (3840, 2160), scale: 1 };

    #[test]
    fn la_place_se_dit_en_pixels() {
        assert_eq!(Room::of((3840, 2160), 2.0, (2400, 1500)), Room { max: (3840, 2160), scale: 2 });
        assert_eq!(Room::of((1920, 1080), 1.25, (1200, 800)).scale, 1);
        // Un système qui annonce son écran en points : l'image, elle, est en pixels.
        assert_eq!(Room::of((1920, 1080), 2.0, (3840, 2160)).max, (3840, 2160));
    }

    #[test]
    fn a_l_ouverture_tout_se_dit_puis_seulement_ce_qui_change() {
        let mut f = Follower::default();
        assert_eq!(f.tell(Some(ROOM), false, (1600, 900), false), [Tell::Follow(Some(ROOM)), Tell::FullScreen(false), Tell::Image(1600, 900)]);
        assert!(f.tell(Some(ROOM), false, (1600, 900), false).is_empty());
        assert_eq!(f.tell(Some(ROOM), false, (1500, 900), false), [Tell::Image(1500, 900)]);
        // Une fenêtre passée sur un autre écran garde la place et l'échelle du début.
        assert!(f.tell(Some(Room { max: (1920, 1080), scale: 2 }), false, (1500, 900), false).is_empty());
        // Un plus grand écran se branche : la place grandit, à la même échelle.
        assert_eq!(f.tell(Some(Room { max: (5120, 2160), scale: 2 }), false, (1500, 900), false), [Tell::Follow(Some(Room { max: (5120, 2160), scale: 1 }))]);
        assert!(f.tell(Some(ROOM), false, (1500, 900), false).is_empty());
    }

    #[test]
    fn le_plein_ecran_se_dit_a_l_aller_et_au_retour() {
        let mut f = Follower::default();
        f.tell(Some(ROOM), false, (1600, 900), false);
        assert_eq!(f.tell(Some(ROOM), false, (1600, 900), true), [Tell::FullScreen(true)]);
        f.tell(Some(ROOM), false, (3840, 2160), true);
        assert_eq!((f.full(), f.windowed()), (true, Some((1600, 900))), "l'ordinateur garde la taille de la fenêtre");
        assert_eq!(f.tell(Some(ROOM), false, (3840, 2160), false), [Tell::FullScreen(false), Tell::Image(3840, 2160)], "le plein écran d'abord");
        assert_eq!(f.tell(Some(ROOM), false, (1600, 900), false), [Tell::Image(1600, 900)]);
        // Ouverte en plein écran : l'ordinateur a la taille de l'écran.
        let mut f = Follower::opened((3840, 2160));
        f.tell(Some(ROOM), false, (3840, 2160), true);
        assert_eq!(f.windowed(), Some((3840, 2160)));
        // Choisi en plein écran : aucune taille de fenêtre n'est connue.
        let mut f = Follower::default();
        assert_eq!(f.tell(Some(ROOM), false, (3840, 2160), true)[1], Tell::FullScreen(true));
        assert_eq!(f.windowed(), None);
    }

    #[test]
    fn quitter_le_reglage_se_dit_une_fois() {
        let mut f = Follower::default();
        assert!(f.tell(None, false, (1600, 900), false).is_empty(), "jamais choisi : rien à dire");
        f.tell(Some(ROOM), false, (1600, 900), false);
        assert_eq!(f.tell(None, false, (1600, 900), false), [Tell::Follow(None)]);
        assert!(f.tell(None, false, (1500, 900), true).is_empty() && !f.on());
    }

    #[test]
    fn alleger_borne_la_taille_suivie() {
        let mut f = Follower::default();
        f.tell(Some(ROOM), false, (2560, 1440), false);
        assert_eq!(f.tell(Some(ROOM), true, (2560, 1440), false), [Tell::Follow(Some(Room { max: (3840, 1080), scale: 1 }))]);
        assert_eq!(f.tell(Some(ROOM), false, (2560, 1440), false), [Tell::Follow(Some(ROOM))]);
    }
}
