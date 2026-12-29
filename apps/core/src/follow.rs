//! « Comme la fenêtre » (docs/ecran-fenetre.md) : quand et à quelle taille
//! l'écran de l'ordinateur suit la fenêtre de l'app.
//!
//! Une règle pure, sans réseau ni horloge à elle : l'app dit la taille de sa
//! fenêtre, la session demande [`Follow::due`] et agit. Elle garantit :
//! - rien pendant le geste, ni en plein écran ;
//! - une taille que l'encodeur et l'échelle acceptent, dans les bornes ;
//! - pas d'aller-retour : un délai entre deux changements, et une taille
//!   refusée n'est pas redemandée ;
//! - pendant un jeu, une question avant chaque changement ;
//! - deux échecs de suite, et l'écran ne suit plus jusqu'à ce que la personne
//!   le redemande.

use std::time::{Duration, Instant};

/// La fin d'un geste que l'app ne sait pas dire : la fenêtre n'a pas bougé
/// depuis ce temps.
pub const SETTLE: Duration = Duration::from_millis(400);
/// Quand la Station refait l'écran (Windows, KDE, Station d'avant) : quelques
/// secondes par changement, on s'assure que la taille est la bonne.
pub const SETTLE_REBUILT: Duration = Duration::from_millis(1200);
/// L'app a dit la fin du geste (macOS, Windows).
pub const SETTLE_RELEASED: Duration = Duration::from_millis(80);
/// Entre la fin d'un changement et le suivant.
pub const REST: Duration = Duration::from_millis(800);
pub const REST_REBUILT: Duration = Duration::from_secs(3);
/// Les bornes d'Admin (`Mode::validate`).
pub const SMALLEST: Size = Size { width: 640, height: 480 };
pub const LARGEST: Size = Size { width: 7680, height: 4320 };
/// Échecs de suite avant de ne plus suivre.
const FAILURES: u8 = 2;

/// Une taille en pixels de l'image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

/// Ce que l'écran de l'ordinateur peut prendre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// La plus grande taille : celle réservée au début de la session, ou celle
    /// du format vidéo (4096 pixels de côté en H.264).
    pub max: Size,
    /// Pixels par point sur l'ordinateur (1 ou 2) : une moitié de point donne
    /// un texte flou.
    pub scale: u32,
    /// La Station change la taille en direct ; sinon, elle refait l'écran.
    pub live: bool,
}

/// La taille d'écran pour une fenêtre de `window` pixels : dans les bornes,
/// proportions gardées, et des côtés pairs (4:2:0) en points entiers. Arrondie
/// vers le bas : l'image ne dépasse jamais la fenêtre.
pub fn screen_size(window: Size, limits: Limits) -> Size {
    let step = 2 * limits.scale.max(1);
    let (w, h) = (f64::from(window.width.max(1)), f64::from(window.height.max(1)));
    let max = Size { width: limits.max.width.min(LARGEST.width), height: limits.max.height.min(LARGEST.height) };
    let fit = (f64::from(max.width) / w).min(f64::from(max.height) / h).min(1.0);
    let side = |v: f64, low: u32, high: u32| {
        let v = (v * fit + 1e-6) as u32;
        // Sous la borne d'Admin, la borne : l'image est alors réduite.
        (v / step * step).clamp(low.next_multiple_of(step), (high / step * step).max(low.next_multiple_of(step)))
    };
    Size { width: side(w, SMALLEST.width, max.width), height: side(h, SMALLEST.height, max.height) }
}

/// Ce que la session doit faire maintenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Rien à attendre.
    Idle,
    /// Revenir dans ce temps, au plus tard.
    In(Duration),
    /// Demander cette taille ; `agreed` : la personne a accepté pendant un jeu.
    Go { size: Size, agreed: bool },
}

#[derive(Debug)]
pub struct Follow {
    limits: Limits,
    /// La taille de l'écran de l'ordinateur.
    screen: Size,
    /// Celle que la fenêtre demande.
    wanted: Size,
    /// Quand cette demande sera mûre ; `None` : rien ne change.
    ready_at: Option<Instant>,
    /// La souris tient encore le bord de la fenêtre.
    dragging: bool,
    full_screen: bool,
    /// Un changement est en cours sur l'ordinateur.
    changing: Option<Size>,
    /// Pas avant cet instant.
    rest_until: Option<Instant>,
    /// La taille que l'ordinateur ou la personne a refusée.
    refused: Option<Size>,
    /// Un jeu est ouvert : la taille sur laquelle porte la question posée.
    question: Option<Size>,
    agreed: Option<Size>,
    /// Demandée, puis obtenue : l'ordinateur arrondit autrement que nous.
    rounded: Option<(Size, Size)>,
    failures: u8,
}

impl Follow {
    /// `screen` : la taille de l'écran au début de la session.
    pub fn new(limits: Limits, screen: Size) -> Self {
        Self {
            limits,
            screen,
            wanted: screen,
            ready_at: None,
            dragging: false,
            full_screen: false,
            changing: None,
            rest_until: None,
            refused: None,
            question: None,
            agreed: None,
            rounded: None,
            failures: 0,
        }
    }

    fn settle(&self) -> Duration {
        if self.limits.live { SETTLE } else { SETTLE_REBUILT }
    }

    /// Une autre Station, un autre format vidéo : d'autres bornes.
    pub fn set_limits(&mut self, limits: Limits) {
        self.limits = limits;
    }

    /// L'écran de l'ordinateur a changé autrement (reprise de la session,
    /// format qui ramène la définition).
    pub fn screen_is(&mut self, screen: Size) {
        if self.changing.is_none() {
            self.screen = screen;
        }
    }

    /// La zone de l'image, en pixels. Vrai si la question posée n'a plus
    /// d'objet (l'app la retire).
    pub fn window(&mut self, window: Size, now: Instant) -> bool {
        // Une fenêtre réduite ou pas encore posée n'est pas une taille.
        if window.width < 64 || window.height < 64 || self.full_screen {
            return false;
        }
        let wanted = screen_size(window, self.limits);
        // Redemander la même donnerait le même arrondi.
        let wanted = self.rounded.filter(|r| r.0 == wanted).map_or(wanted, |r| r.1);
        if wanted == self.wanted {
            // Une fenêtre qui bouge sans changer de taille n'attend pas plus.
            return false;
        }
        self.wanted = wanted;
        self.agreed = None;
        if self.refused != Some(wanted) {
            self.refused = None;
        }
        self.ready_at = Some(now + self.settle());
        self.question.take_if(|q| *q != wanted).is_some()
    }

    /// Le geste commence ou finit, quand le système le dit.
    pub fn dragging(&mut self, on: bool, now: Instant) {
        if std::mem::replace(&mut self.dragging, on) && !on && self.ready_at.is_some() {
            self.ready_at = Some(now + SETTLE_RELEASED);
        }
    }

    /// En plein écran, l'écran de l'ordinateur garde sa taille ; au retour, la
    /// fenêtre redonne la sienne.
    /// Vrai si la question posée n'a plus d'objet.
    pub fn full_screen(&mut self, on: bool) -> bool {
        self.full_screen = on;
        if on {
            self.wanted = self.screen;
            self.ready_at = None;
            self.agreed = None;
        }
        on && self.question.take().is_some()
    }

    pub fn due(&mut self, now: Instant) -> Step {
        let Some(ready) = self.ready_at else { return Step::Idle };
        if self.wanted == self.screen || self.refused == Some(self.wanted) {
            self.ready_at = self.changing.and(self.ready_at);
            return Step::Idle;
        }
        if self.full_screen || self.dragging || self.changing.is_some() || self.question.is_some() || self.gave_up() {
            return Step::Idle;
        }
        let at = self.rest_until.map_or(ready, |r| r.max(ready));
        if at > now {
            return Step::In(at - now);
        }
        self.changing = Some(self.wanted);
        Step::Go { size: self.wanted, agreed: self.agreed == Some(self.wanted) }
    }

    /// Un jeu est ouvert sur l'ordinateur : rien n'a changé, la question se
    /// pose. Faux si elle n'a plus d'objet (la fenêtre a encore changé).
    pub fn game(&mut self, now: Instant) -> bool {
        let Some(size) = self.changing.take() else { return false };
        if size != self.wanted || self.full_screen {
            self.ready_at.get_or_insert(now);
            return false;
        }
        self.question = Some(size);
        true
    }

    pub fn asks(&self) -> bool {
        self.question.is_some()
    }

    pub fn question(&self) -> Option<Size> {
        self.question
    }

    /// La session n'était pas prête : à redemander.
    pub fn postponed(&mut self, now: Instant) {
        if self.changing.take().is_some() {
            self.ready_at = Some(now + SETTLE);
        }
    }

    /// La réponse de la personne.
    pub fn answer(&mut self, yes: bool, now: Instant) {
        let Some(size) = self.question.take() else { return };
        if yes {
            self.agreed = Some(size);
            self.ready_at = Some(now);
        } else {
            self.refused = Some(size);
        }
    }

    /// L'ordinateur a changé ; `screen` : la taille obtenue.
    pub fn changed(&mut self, screen: Size, now: Instant) {
        let asked = self.changing.take();
        self.screen = screen;
        self.failures = 0;
        self.agreed = None;
        self.rounded = asked.filter(|a| *a != screen).map(|a| (a, screen));
        if asked == Some(self.wanted) {
            self.wanted = screen;
        }
        self.rest(now);
    }

    /// L'ordinateur a gardé sa taille d'avant. Vrai si l'écran ne suit plus.
    pub fn failed(&mut self, now: Instant) -> bool {
        self.refused = self.changing.take();
        self.agreed = None;
        self.failures = self.failures.saturating_add(1);
        self.rest(now);
        self.gave_up()
    }

    pub fn gave_up(&self) -> bool {
        self.failures >= FAILURES
    }

    fn rest(&mut self, now: Instant) {
        self.rest_until = Some(now + if self.limits.live { REST } else { REST_REBUILT });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: Limits = Limits { max: Size { width: 3840, height: 2160 }, scale: 1, live: true };

    fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn go(width: u32, height: u32) -> Step {
        Step::Go { size: size(width, height), agreed: false }
    }

    #[test]
    fn une_taille_que_l_encodeur_et_l_echelle_acceptent() {
        assert_eq!(screen_size(size(1375, 887), LIVE), size(1374, 886));
        // Retina : des points entiers et pairs.
        assert_eq!(screen_size(size(2751, 1773), Limits { scale: 2, ..LIVE }), size(2748, 1772));
        // Trop grande : ramenée, proportions gardées.
        assert_eq!(screen_size(size(5120, 2880), LIVE), size(3840, 2160));
        assert_eq!(screen_size(size(5120, 1440), LIVE), size(3840, 1080));
        // H.264 sur 4096 pixels.
        assert_eq!(screen_size(size(5120, 2880), Limits { max: size(4096, 4096), ..LIVE }), size(4096, 2304));
        // Trop petite : la borne d'Admin.
        assert_eq!(screen_size(size(300, 200), LIVE), size(640, 480));
        assert_eq!(screen_size(size(500, 1200), LIVE), size(640, 1200));
        for scale in 1..=2 {
            for w in (100..8000).step_by(37) {
                let s = screen_size(size(w, w * 9 / 16 + 1), Limits { scale, ..LIVE });
                assert!(s.width % (2 * scale) == 0 && s.height % (2 * scale) == 0, "{w} : {s:?}");
                assert!(s.width >= 640 && s.height >= 480 && s.width <= 3840 && s.height <= 2160, "{w} : {s:?}");
            }
        }
    }

    #[test]
    fn rien_avant_la_fin_du_geste() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        assert_eq!(f.due(t), Step::Idle);
        // Sans fin de geste dite : la fenêtre doit rester tranquille.
        for i in 0..20 {
            f.window(size(1300 + 10 * i, 800), t + ms(50 * u64::from(i)));
            assert!(matches!(f.due(t + ms(50 * u64::from(i))), Step::In(_)));
        }
        assert_eq!(f.due(t + ms(950 + 399)), Step::In(ms(1)));
        assert_eq!(f.due(t + ms(950 + 400)), go(1490, 800));
        // Une seule fois.
        assert_eq!(f.due(t + ms(5000)), Step::Idle);
        f.changed(size(1490, 800), t + ms(1500));
        assert_eq!(f.due(t + ms(9000)), Step::Idle);
    }

    #[test]
    fn la_souris_qui_tient_le_bord_retient_le_changement() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.dragging(true, t);
        f.window(size(1600, 900), t);
        assert_eq!(f.due(t + ms(10_000)), Step::Idle);
        f.dragging(false, t + ms(10_000));
        assert_eq!(f.due(t + ms(10_000)), Step::In(SETTLE_RELEASED));
        assert_eq!(f.due(t + ms(10_080)), go(1600, 900));
    }

    #[test]
    fn un_geste_revenu_a_son_point_de_depart_ne_change_rien() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        f.window(size(1280, 720), t + ms(100));
        assert_eq!(f.due(t + ms(2000)), Step::Idle);
        assert_eq!(f.due(t + ms(3000)), Step::Idle);
    }

    #[test]
    fn un_ecran_refait_attend_plus_longtemps() {
        let t = Instant::now();
        let mut f = Follow::new(Limits { live: false, ..LIVE }, size(1280, 720));
        f.window(size(1600, 900), t);
        assert_eq!(f.due(t + SETTLE), Step::In(SETTLE_REBUILT - SETTLE));
        assert_eq!(f.due(t + SETTLE_REBUILT), go(1600, 900));
        f.changed(size(1600, 900), t + ms(6000));
        f.window(size(1700, 900), t + ms(6100));
        assert_eq!(f.due(t + ms(7500)), Step::In(ms(1500)));
        assert_eq!(f.due(t + ms(9000)), go(1700, 900));
    }

    #[test]
    fn un_geste_pendant_un_changement_passe_apres_lui() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        assert_eq!(f.due(t + ms(400)), go(1600, 900));
        f.window(size(1000, 700), t + ms(500));
        assert_eq!(f.due(t + ms(2000)), Step::Idle);
        f.changed(size(1600, 900), t + ms(2000));
        assert_eq!(f.due(t + ms(2000)), Step::In(REST));
        assert_eq!(f.due(t + ms(2800)), go(1000, 700));
    }

    #[test]
    fn plein_ecran_l_ordinateur_garde_sa_taille() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        f.full_screen(true);
        f.window(size(3024, 1964), t + ms(100));
        assert_eq!(f.due(t + ms(5000)), Step::Idle);
        // De retour, la fenêtre redonne sa taille.
        f.full_screen(false);
        f.window(size(1280, 720), t + ms(6000));
        assert_eq!(f.due(t + ms(9000)), Step::Idle);
        f.window(size(1400, 800), t + ms(9000));
        assert_eq!(f.due(t + ms(9400)), go(1400, 800));
    }

    #[test]
    fn pendant_un_jeu_la_question_d_abord() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        assert_eq!(f.due(t + ms(400)), go(1600, 900));
        assert!(f.game(t + ms(450)));
        assert_eq!(f.due(t + ms(9000)), Step::Idle, "sans réponse, rien ne change");
        f.answer(true, t + ms(9000));
        assert_eq!(f.due(t + ms(9000)), Step::Go { size: size(1600, 900), agreed: true });
        f.changed(size(1600, 900), t + ms(9500));
        // L'accord ne vaut que pour ce changement.
        f.window(size(1700, 900), t + ms(20_000));
        assert_eq!(f.due(t + ms(20_400)), go(1700, 900));
        assert!(f.game(t + ms(20_450)));
        f.answer(false, t + ms(21_000));
        assert_eq!(f.due(t + ms(30_000)), Step::Idle, "« Non » vaut pour cette taille");
        f.window(size(1800, 900), t + ms(31_000));
        assert_eq!(f.due(t + ms(31_400)), go(1800, 900));
    }

    #[test]
    fn la_question_s_en_va_avec_la_taille_qu_elle_proposait() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        f.due(t + ms(400));
        assert!(f.game(t + ms(450)));
        assert!(!f.window(size(1600, 900), t + ms(500)));
        assert!(f.window(size(1280, 720), t + ms(600)), "l'app la retire");
        f.answer(true, t + ms(700));
        assert_eq!(f.due(t + ms(5000)), Step::Idle);
        // Une fenêtre changée pendant qu'on demandait à l'ordinateur.
        f.window(size(1600, 900), t + ms(6000));
        f.due(t + ms(6400));
        f.window(size(1500, 900), t + ms(6410));
        assert!(!f.game(t + ms(6450)));
        assert_eq!(f.due(t + ms(6810)), go(1500, 900));
    }

    #[test]
    fn une_taille_refusee_n_est_pas_redemandee() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1600, 900), t);
        f.due(t + ms(400));
        assert!(!f.failed(t + ms(500)));
        assert_eq!(f.due(t + ms(9000)), Step::Idle);
        f.window(size(1700, 900), t + ms(10_000));
        assert_eq!(f.due(t + ms(10_400)), go(1700, 900));
        assert!(f.failed(t + ms(10_500)), "deux de suite : l'écran ne suit plus");
        f.window(size(1800, 900), t + ms(20_000));
        assert_eq!(f.due(t + ms(30_000)), Step::Idle);
    }

    #[test]
    fn un_autre_arrondi_de_l_ordinateur_ne_fait_pas_de_boucle() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1280, 720));
        f.window(size(1602, 902), t);
        assert_eq!(f.due(t + ms(400)), go(1602, 902));
        f.changed(size(1600, 896), t + ms(700));
        assert_eq!(f.due(t + ms(9000)), Step::Idle);
        f.window(size(1602, 902), t + ms(9000));
        assert_eq!(f.due(t + ms(9400)), Step::Idle, "la même fenêtre ne redemande rien");
    }
}
