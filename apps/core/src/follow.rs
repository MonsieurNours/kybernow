//! « Comme la fenêtre » (docs/ecran-fenetre.md) : quand et à quelle taille
//! l'écran de l'ordinateur suit la fenêtre de l'app.
//!
//! Une règle pure, sans réseau ni horloge à elle : l'app dit la taille de sa
//! fenêtre, la session demande [`Follow::due`] et agit. Elle garantit :
//! - rien pendant le geste, ni en plein écran ;
//! - une taille que l'encodeur et l'échelle acceptent, dans les bornes ;
//! - un écran qu'il faudrait refaire (Windows, KDE, Station d'avant) ne change
//!   jamais seul : l'app propose « Adapter l'écran » ;
//! - une question avant de gêner un jeu, un enregistrement ou un invité ;
//! - pas d'aller-retour : un délai entre deux changements, et une taille
//!   refusée n'est pas redemandée ;
//! - deux échecs de suite, et l'écran ne suit plus jusqu'à ce que la personne
//!   le redemande.

use std::time::{Duration, Instant};

/// La fin d'un geste que l'app ne sait pas dire : la fenêtre n'a pas bougé
/// depuis ce temps.
pub const SETTLE: Duration = Duration::from_millis(400);
/// L'app a dit la fin du geste (macOS, Windows).
pub const SETTLE_RELEASED: Duration = Duration::from_millis(80);
/// Entre la fin d'un changement et le suivant.
pub const REST: Duration = Duration::from_millis(800);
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
    pub how: How,
}

/// Comment l'écran de cet ordinateur change de taille.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// En direct, à n'importe quelle taille.
    Live,
    /// Il faut le refaire, en quelques secondes : seulement si la personne le
    /// demande. Les tailles qu'il connaît déjà se prennent en direct.
    OnRequest,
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

/// Une taille connue de l'écran vaut celle de la fenêtre à un centième près :
/// l'image s'y ajuste sans que le texte s'en ressente.
fn close(a: Size, b: Size) -> bool {
    let near = |a: u32, b: u32| a.abs_diff(b) * 100 <= b;
    near(a.width, b.width) && near(a.height, b.height)
}

/// Ce qu'un changement de taille gênerait sur l'ordinateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    Game,
    /// L'écran refait, un enregistrement en cours peut s'arrêter.
    Recording,
    /// L'écran refait, les invités du partage perdent l'image.
    Guests,
}

/// Ce que l'app montre, tant que la fenêtre garde cette taille.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// « Adapter l'écran », sans insister.
    Offer(Size),
    /// « Adapter l'écran à cette fenêtre ? », et pourquoi on le demande.
    Question(Size, Vec<Reason>),
}

/// Ce que la session doit faire maintenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Rien à attendre.
    Idle,
    /// Revenir dans ce temps, au plus tard.
    In(Duration),
    /// Proposer « Adapter l'écran » ([`Follow::pending`]).
    Offer,
    /// Demander cette taille. `rebuild` : l'écran est à refaire ; `agreed` : la
    /// personne sait ce que cela gêne.
    Go { size: Size, rebuild: bool, agreed: bool },
}

#[derive(Debug)]
pub struct Follow {
    limits: Limits,
    /// Tailles que l'écran prend sans être refait ([`How::OnRequest`]).
    known: Vec<Size>,
    /// La taille de l'écran de l'ordinateur.
    screen: Size,
    /// La zone de l'image, telle que l'app la dit.
    window: Size,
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
    pending: Option<Pending>,
    /// « Adapter l'écran » choisi pour cette taille.
    asked: Option<Size>,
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
            known: Vec::new(),
            screen,
            window: screen,
            wanted: screen,
            ready_at: None,
            dragging: false,
            full_screen: false,
            changing: None,
            rest_until: None,
            refused: None,
            pending: None,
            asked: None,
            agreed: None,
            rounded: None,
            failures: 0,
        }
    }

    /// Une autre Station, un autre format vidéo : d'autres bornes.
    pub fn set_limits(&mut self, limits: Limits, known: &[Size]) {
        self.limits = limits;
        if self.known != known {
            self.known = known.to_vec();
        }
    }

    /// L'écran préparé sans cette règle (ouverture, reprise de la session) :
    /// `asked` demandé, `screen` obtenu. L'ordinateur ou le format vidéo a pu
    /// ramener la définition : la même fenêtre ne le redemande pas.
    pub fn screen_is(&mut self, asked: Size, screen: Size) {
        if self.changing.is_none() {
            self.screen = screen;
            self.rounded = (asked != screen).then(|| (screen_size(asked, self.limits), screen));
        }
    }

    /// L'écran a déjà la taille de la fenêtre. Un écart d'arrondi ne compte
    /// pas : l'app arrondit sa fenêtre à 2 pixels à l'ouverture, la règle à 4
    /// sur Retina, et l'image repartirait pour rien.
    fn in_place(&self) -> bool {
        let step = 2 * self.limits.scale.max(1);
        let side = |screen: u32, wanted: u32, window: u32| screen == wanted || (screen.abs_diff(wanted) < step && screen < window + 2);
        self.rounded == Some((self.wanted, self.screen))
            || (side(self.screen.width, self.wanted.width, self.window.width) && side(self.screen.height, self.wanted.height, self.window.height))
    }

    /// La zone de l'image, en pixels. Vrai si ce que l'app montre
    /// ([`Self::pending`]) n'a plus d'objet.
    pub fn window(&mut self, window: Size, now: Instant) -> bool {
        // Une fenêtre réduite ou pas encore posée n'est pas une taille.
        if window.width < 64 || window.height < 64 || self.full_screen {
            return false;
        }
        self.window = window;
        let wanted = screen_size(window, self.limits);
        // Redemander la même donnerait le même arrondi.
        let wanted = self.rounded.filter(|r| r.0 == wanted).map_or(wanted, |r| r.1);
        let wanted = self.known_near(wanted).unwrap_or(wanted);
        if wanted == self.wanted {
            // Une fenêtre qui bouge sans changer de taille n'attend pas plus.
            return false;
        }
        self.wanted = wanted;
        self.agreed = None;
        self.asked = None;
        if self.refused != Some(wanted) {
            self.refused = None;
        }
        self.ready_at = Some(now + SETTLE);
        self.pending.take().is_some()
    }

    /// La taille connue de l'écran la plus proche, si elle tombe juste. Celle
    /// qu'il a déjà compte : la fenêtre n'a alors rien à demander.
    fn known_near(&self, wanted: Size) -> Option<Size> {
        if self.limits.how == How::Live {
            return None;
        }
        let known = self.known.iter().copied().chain([self.screen]);
        let far = |s: &Size| s.width.abs_diff(wanted.width) + s.height.abs_diff(wanted.height);
        known.filter(|s| close(*s, wanted) && s.width <= self.limits.max.width && s.height <= self.limits.max.height).min_by_key(far)
    }

    /// Cette taille demande de refaire l'écran.
    fn rebuilds(&self, size: Size) -> bool {
        self.limits.how == How::OnRequest && !self.known.contains(&size)
    }

    /// Le geste commence ou finit, quand le système le dit.
    pub fn dragging(&mut self, on: bool, now: Instant) {
        if std::mem::replace(&mut self.dragging, on) && !on && self.ready_at.is_some() {
            self.ready_at = Some(now + SETTLE_RELEASED);
        }
    }

    /// En plein écran, l'écran de l'ordinateur garde sa taille ; au retour, la
    /// fenêtre redonne la sienne. Vrai si ce que l'app montre n'a plus d'objet.
    pub fn full_screen(&mut self, on: bool) -> bool {
        self.full_screen = on;
        if on {
            self.wanted = self.screen;
            self.ready_at = None;
            self.agreed = None;
            self.asked = None;
        }
        on && self.pending.take().is_some()
    }

    pub fn due(&mut self, now: Instant) -> Step {
        let Some(ready) = self.ready_at else { return Step::Idle };
        if self.in_place() || self.refused == Some(self.wanted) {
            self.ready_at = self.changing.and(self.ready_at);
            return Step::Idle;
        }
        if self.full_screen || self.dragging || self.changing.is_some() || self.pending.is_some() || self.gave_up() {
            return Step::Idle;
        }
        let at = self.rest_until.map_or(ready, |r| r.max(ready));
        if at > now {
            return Step::In(at - now);
        }
        let (size, rebuild) = (self.wanted, self.rebuilds(self.wanted));
        if rebuild && self.asked != Some(size) {
            self.pending = Some(Pending::Offer(size));
            return Step::Offer;
        }
        self.changing = Some(size);
        Step::Go { size, rebuild, agreed: self.agreed == Some(size) }
    }

    /// Ce changement gênerait quelque chose : rien n'a changé, la question se
    /// pose. Faux si elle n'a plus d'objet (la fenêtre a encore changé).
    pub fn ask(&mut self, reasons: Vec<Reason>, now: Instant) -> bool {
        let Some(size) = self.changing.take() else { return false };
        if size != self.wanted || self.full_screen {
            self.ready_at.get_or_insert(now);
            return false;
        }
        self.pending = Some(Pending::Question(size, reasons));
        true
    }

    /// Ce que l'app montre en ce moment.
    pub fn pending(&self) -> Option<&Pending> {
        self.pending.as_ref()
    }

    /// La session n'était pas prête : à redemander.
    pub fn postponed(&mut self, now: Instant) {
        if self.changing.take().is_some() {
            self.ready_at = Some(now + SETTLE);
        }
    }

    /// La réponse de la personne, à la proposition ou à la question.
    pub fn answer(&mut self, yes: bool, now: Instant) {
        let (size, agreed) = match self.pending.take() {
            Some(Pending::Offer(size)) => (size, None),
            Some(Pending::Question(size, _)) => (size, Some(size)),
            None => return,
        };
        if yes {
            self.asked = Some(size);
            self.agreed = agreed;
            self.ready_at = Some(now);
            // Elle vient de le demander : tout de suite.
            self.rest_until = None;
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
        self.asked = None;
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
        self.asked = None;
        self.failures = self.failures.saturating_add(1);
        self.rest(now);
        self.gave_up()
    }

    pub fn gave_up(&self) -> bool {
        self.failures >= FAILURES
    }

    fn rest(&mut self, now: Instant) {
        self.rest_until = Some(now + REST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: Limits = Limits { max: Size { width: 3840, height: 2160 }, scale: 1, how: How::Live };

    fn size(width: u32, height: u32) -> Size {
        Size { width, height }
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }
    fn go(width: u32, height: u32) -> Step {
        Step::Go { size: size(width, height), rebuild: false, agreed: false }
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

    /// La session s'ouvre à la taille de la fenêtre, arrondie par l'app à
    /// 2 pixels : sans geste, rien ne repart.
    #[test]
    fn une_fenetre_ouverte_sans_geste_ne_relance_rien() {
        let t = Instant::now();
        for how in [How::Live, How::OnRequest] {
            for scale in 1..=2 {
                let limits = Limits { scale, how, ..LIVE };
                for i in 0..2000 {
                    let window = size(700 + i, 500 + i * 7 % 1500);
                    let opened = size(window.width / 2 * 2, window.height / 2 * 2);
                    // L'app redit sa fenêtre en pixels, ou déjà arrondie.
                    for said in [window, opened] {
                        let mut f = Follow::new(limits, opened);
                        f.window(said, t);
                        assert_eq!(f.due(t + SETTLE), Step::Idle, "{how:?}, échelle {scale}, fenêtre {window:?}");
                    }
                }
            }
        }
        // Un vrai geste, même d'un point : l'image ne dépasse pas la fenêtre.
        let mut f = Follow::new(Limits { scale: 2, ..LIVE }, size(2750, 1774));
        f.window(size(2748, 1774), t);
        assert_eq!(f.due(t + SETTLE), go(2748, 1772));
    }

    /// PyroWave a ramené la définition, ou l'ordinateur l'a arrondie, dès
    /// l'ouverture : la même fenêtre ne la redemande pas.
    #[test]
    fn une_definition_ramenee_a_l_ouverture_reste() {
        let t = Instant::now();
        let mut f = Follow::new(LIVE, size(1920, 1200));
        f.screen_is(size(2880, 1800), size(1920, 1200));
        f.window(size(2880, 1800), t);
        assert_eq!(f.due(t + SETTLE), Step::Idle);
        f.window(size(2400, 1500), t);
        assert_eq!(f.due(t + SETTLE), go(2400, 1500));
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

    const ASKED: Limits = Limits { how: How::OnRequest, ..LIVE };

    #[test]
    fn un_ecran_a_refaire_ne_change_que_sur_demande() {
        let t = Instant::now();
        let mut f = Follow::new(ASKED, size(1280, 720));
        f.window(size(1600, 1000), t);
        assert_eq!(f.due(t + ms(400)), Step::Offer);
        assert_eq!(f.pending(), Some(&Pending::Offer(size(1600, 1000))));
        assert_eq!(f.due(t + ms(60_000)), Step::Idle, "proposé une fois, jamais fait seul");
        // La fenêtre bouge encore : la proposition suit.
        assert!(f.window(size(1700, 1000), t + ms(60_000)));
        assert_eq!(f.due(t + ms(60_400)), Step::Offer);
        f.answer(true, t + ms(61_000));
        assert_eq!(f.due(t + ms(61_000)), Step::Go { size: size(1700, 1000), rebuild: true, agreed: false });
        // Un enregistrement en cours : la question, puis le changement.
        assert!(f.ask(vec![Reason::Recording], t + ms(61_010)));
        f.answer(true, t + ms(62_000));
        assert_eq!(f.due(t + ms(62_000)), Step::Go { size: size(1700, 1000), rebuild: true, agreed: true });
        f.changed(size(1700, 1000), t + ms(66_000));
        // La demande ne vaut que pour cette taille.
        f.window(size(1800, 1000), t + ms(70_000));
        assert_eq!(f.due(t + ms(70_400)), Step::Offer);
        f.answer(false, t + ms(71_000));
        assert_eq!(f.due(t + ms(80_000)), Step::Idle);
        // Revenue à la taille de l'écran : plus rien à proposer.
        f.window(size(1900, 1000), t + ms(90_000));
        assert_eq!(f.due(t + ms(90_400)), Step::Offer);
        assert!(f.window(size(1700, 1000), t + ms(91_000)));
        assert_eq!(f.due(t + ms(99_000)), Step::Idle);
    }

    #[test]
    fn une_taille_connue_de_l_ecran_se_prend_en_direct() {
        let t = Instant::now();
        let mut f = Follow::new(ASKED, size(1600, 1000));
        f.set_limits(ASKED, &[size(800, 500), size(1200, 750), size(1920, 1080), size(2400, 1500)]);
        // À un centième près : la taille connue, sans rien demander.
        f.window(size(1208, 746), t);
        assert_eq!(f.due(t + ms(400)), Step::Go { size: size(1200, 750), rebuild: false, agreed: false });
        f.changed(size(1200, 750), t + ms(600));
        assert_eq!(f.due(t + ms(5000)), Step::Idle);
        // Plus loin : seulement proposé.
        f.window(size(1240, 750), t + ms(6000));
        assert_eq!(f.due(t + ms(6400)), Step::Offer);
        // Tout près de la taille en place : rien.
        assert!(f.window(size(1206, 752), t + ms(7000)));
        assert_eq!(f.due(t + ms(9000)), Step::Idle);
        // En direct, la taille exacte vaut mieux qu'une taille connue.
        let mut f = Follow::new(LIVE, size(1600, 1000));
        f.set_limits(LIVE, &[size(1200, 750)]);
        f.window(size(1208, 746), t);
        assert_eq!(f.due(t + ms(400)), go(1208, 746));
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
        assert!(f.ask(vec![Reason::Game], t + ms(450)));
        assert_eq!(f.due(t + ms(9000)), Step::Idle, "sans réponse, rien ne change");
        f.answer(true, t + ms(9000));
        assert_eq!(f.due(t + ms(9000)), Step::Go { size: size(1600, 900), rebuild: false, agreed: true });
        f.changed(size(1600, 900), t + ms(9500));
        // L'accord ne vaut que pour ce changement.
        f.window(size(1700, 900), t + ms(20_000));
        assert_eq!(f.due(t + ms(20_400)), go(1700, 900));
        assert!(f.ask(vec![Reason::Game], t + ms(20_450)));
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
        assert!(f.ask(vec![Reason::Game], t + ms(450)));
        assert!(!f.window(size(1600, 900), t + ms(500)));
        assert!(f.window(size(1280, 720), t + ms(600)), "l'app la retire");
        f.answer(true, t + ms(700));
        assert_eq!(f.due(t + ms(5000)), Step::Idle);
        // Une fenêtre changée pendant qu'on demandait à l'ordinateur.
        f.window(size(1600, 900), t + ms(6000));
        f.due(t + ms(6400));
        f.window(size(1500, 900), t + ms(6410));
        assert!(!f.ask(vec![Reason::Game], t + ms(6450)));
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
