//! La personne est-elle là ? (docs/sessions-inactives.md). L'app mesure le
//! temps depuis la dernière vraie action, la Station décide.
//!
//! Une vraie action, même brève, compte toujours. Ne comptent pas : une
//! touche tenue qui se répète, une souris ou un stick posés qui tremblent, un
//! pointeur qui dérive tout droit. Dans le doute, c'est une action : mieux
//! vaut une session qui dure qu'une personne coupée.
//!
//! Rien n'est écrit au journal : ni l'action, ni sa sorte, ni son heure. Sur
//! le chemin des entrées, une lecture de l'horloge et quelques comparaisons.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use super::clock::Clock;
use super::pad_combo::PadId;

/// Le pointeur doit s'éloigner d'autant (points de souris, ou pixels de
/// l'ordinateur) : un capteur posé ne va que d'un point ou deux.
const MOVED: f64 = 6.0;
/// Sans rien pendant ce temps, le mouvement suivant repart de là.
const STILL: u64 = 3_000;
/// Tout droit, sans changer de cap, pendant ce temps : une dérive. Un geste
/// tourne ou s'arrête bien avant.
const DRIFT: u64 = 5_000;
/// Même cap : à 18° près (cosinus).
const SAME_WAY: f64 = 0.95;
/// Un stick ou une gâchette doit bouger d'un quart de sa course…
const AXIS_MOVED: i32 = 8_192;
/// … en moins d'une seconde.
const AXIS_WITHIN: u64 = 1_000;
/// Un quart de cran de molette.
const WHEEL_MOVED: f64 = 0.25;

type Listener = Box<dyn Fn() + Send + Sync>;

/// Une par session, gardée d'une reconnexion à l'autre : une coupure ne rend
/// pas la personne présente.
pub struct Presence {
    clock: Arc<dyn Clock>,
    /// Dernière action sûre (ms de l'horloge).
    acted: AtomicU64,
    /// Dernier mouvement de pointeur, annulé s'il se révèle une dérive.
    moved: AtomicU64,
    /// L'image est déjà arrivée une fois : avant, un chargement long ne
    /// compte pas comme une absence.
    seen: AtomicBool,
    /// L'avis affiché (0 : aucun). Une action le lève tout de suite.
    notice: AtomicU64,
    motions: Mutex<Motions>,
    /// Appelé quand une action lève l'avis (la session l'enlève de l'écran).
    here: OnceLock<Listener>,
    /// Pour répondre à la Station sans attendre le signe de vie suivant.
    answered: Mutex<bool>,
    wake: Condvar,
}

#[derive(Default)]
struct Motions {
    /// Touches et boutons tenus : seul un changement compte.
    held: HashSet<(PadId, u32)>,
    relative: Motion,
    absolute: Motion,
    wheel: Motion,
    axes: HashMap<(PadId, u32), Axis>,
}

#[derive(Default)]
struct Motion {
    at: (f64, f64),
    /// L'écran de la position (positions absolues).
    screen: Option<u32>,
    from: (f64, f64),
    last: u64,
    run: Option<Run>,
}

/// Une suite de mouvements dans le même sens.
struct Run {
    way: (f64, f64),
    since: u64,
    /// Le dernier mouvement compté avant elle, repris si c'est une dérive.
    before: u64,
    drift: bool,
}

struct Axis {
    from: i32,
    since: u64,
    last: i32,
}

/// Une touche du clavier, dans [`Motions::held`] : hors des boutons de manette.
const KEYBOARD: u32 = 1 << 31;

impl Presence {
    pub fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        let now = millis(&clock);
        Arc::new(Self {
            clock,
            acted: AtomicU64::new(now),
            moved: AtomicU64::new(0),
            seen: AtomicBool::new(false),
            notice: AtomicU64::new(0),
            motions: Mutex::default(),
            here: OnceLock::new(),
            answered: Mutex::new(false),
            wake: Condvar::new(),
        })
    }

    /// Une vraie action : touche, clic, toucher, « Rester », menu de la session.
    pub fn act(&self) {
        self.acted.store(millis(&self.clock), Ordering::Relaxed);
        self.answer();
    }

    /// Le temps depuis la dernière vraie action ; nul tant que l'image n'est
    /// jamais arrivée.
    pub fn idle(&self) -> Duration {
        if !self.seen.load(Ordering::Relaxed) {
            return Duration::ZERO;
        }
        let last = self.acted.load(Ordering::Relaxed).max(self.moved.load(Ordering::Relaxed));
        Duration::from_millis(millis(&self.clock).saturating_sub(last))
    }

    /// Première image de la session : l'absence se compte à partir d'elle. Une
    /// image qui revient après une coupure n'est pas une action.
    pub(crate) fn image_shown(&self) {
        if !self.seen.swap(true, Ordering::Relaxed) {
            self.acted.store(millis(&self.clock), Ordering::Relaxed);
        }
    }

    /// Une touche (son scancode) ; la répétition automatique ne compte pas.
    pub(crate) fn key(&self, scancode: u16, pressed: bool) {
        self.held(0, KEYBOARD | u32::from(scancode), pressed);
    }

    pub(crate) fn pad_button(&self, id: PadId, button: u32, pressed: bool) {
        self.held(id, button, pressed);
    }

    fn held(&self, id: PadId, code: u32, pressed: bool) {
        let mut m = self.motions.lock().unwrap();
        let changed = if pressed { m.held.insert((id, code)) } else { m.held.remove(&(id, code)) };
        drop(m);
        if changed {
            self.act();
        }
    }

    /// Souris prise par le jeu : de combien elle a bougé.
    pub(crate) fn moved_by(&self, dx: f64, dy: f64) {
        let now = millis(&self.clock);
        let mut m = self.motions.lock().unwrap();
        let at = (m.relative.at.0 + dx, m.relative.at.1 + dy);
        let counted = m.relative.go(at, now, &self.moved);
        drop(m);
        if counted {
            self.answer();
        }
    }

    /// Pointeur (ou stylet) à cette position de l'écran `screen`.
    pub(crate) fn moved_to(&self, screen: u32, x: f64, y: f64) {
        let now = millis(&self.clock);
        let mut m = self.motions.lock().unwrap();
        let a = &mut m.absolute;
        let counted = match a.screen.replace(screen) {
            Some(s) if s == screen => a.go((x, y), now, &self.moved),
            // La première position ne dit pas que la souris a bougé ; passer
            // d'un écran à l'autre, si.
            other => {
                *a = Motion { at: (x, y), from: (x, y), screen: Some(screen), last: now, run: None };
                if other.is_some() {
                    self.moved.store(now, Ordering::Relaxed);
                }
                other.is_some()
            }
        };
        drop(m);
        if counted {
            self.answer();
        }
    }

    pub(crate) fn wheel(&self, dx: f64, dy: f64) {
        let now = millis(&self.clock);
        let mut m = self.motions.lock().unwrap();
        let w = &mut m.wheel;
        w.rest(now);
        w.at = (w.at.0 + dx, w.at.1 + dy);
        let counted = (w.at.0 - w.from.0).hypot(w.at.1 - w.from.1) >= WHEEL_MOVED;
        if counted {
            w.from = w.at;
        }
        drop(m);
        if counted {
            self.act();
        }
    }

    pub(crate) fn pad_axis(&self, id: PadId, axis: u32, value: i16) {
        let (now, value) = (millis(&self.clock), i32::from(value));
        let mut m = self.motions.lock().unwrap();
        let a = m.axes.entry((id, axis)).or_insert(Axis { from: 0, since: now, last: 0 });
        if now.saturating_sub(a.since) > AXIS_WITHIN {
            (a.from, a.since) = (a.last, now);
        }
        a.last = value;
        let counted = (value - a.from).abs() >= AXIS_MOVED;
        if counted {
            (a.from, a.since) = (value, now);
        }
        drop(m);
        if counted {
            self.act();
        }
    }

    // MARK: - L'avis

    /// Qui prévenir quand une action lève l'avis. Une fois par session.
    pub(crate) fn on_here(&self, f: impl Fn() + Send + Sync + 'static) {
        let _ = self.here.set(Box::new(f));
    }

    /// L'avis `id` est à l'écran (0 : plus aucun).
    pub(crate) fn warned(&self, id: u64) {
        self.notice.store(id, Ordering::SeqCst);
    }

    /// L'avis à l'écran, que le signe de vie confirme à la Station.
    pub(crate) fn notice(&self) -> Option<u64> {
        Some(self.notice.load(Ordering::SeqCst)).filter(|id| *id != 0)
    }

    fn answer(&self) {
        if self.notice.load(Ordering::Relaxed) == 0 || self.notice.swap(0, Ordering::SeqCst) == 0 {
            return;
        }
        if let Some(here) = self.here.get() {
            here();
        }
        *self.answered.lock().unwrap() = true;
        self.wake.notify_all();
    }

    /// Attend `period`, ou moins si une action vient de lever l'avis.
    pub(crate) fn nap(&self, period: Duration) {
        let guard = self.answered.lock().unwrap();
        let (mut guard, _) = self.wake.wait_timeout_while(guard, period, |answered| !*answered).unwrap();
        *guard = false;
    }
}

impl Motion {
    /// Immobile depuis [`STILL`] : le mouvement qui vient part d'ici.
    fn rest(&mut self, now: u64) {
        if now.saturating_sub(self.last) > STILL {
            self.from = self.at;
            self.run = None;
        }
        self.last = now;
    }

    /// Vrai si le mouvement compte (`moved` est alors à jour).
    fn go(&mut self, to: (f64, f64), now: u64, moved: &AtomicU64) -> bool {
        self.rest(now);
        self.at = to;
        let (dx, dy) = (to.0 - self.from.0, to.1 - self.from.1);
        let far = dx.hypot(dy);
        if far < MOVED {
            return false;
        }
        self.from = to;
        let way = (dx / far, dy / far);
        match &mut self.run {
            Some(run) if run.way.0 * way.0 + run.way.1 * way.1 >= SAME_WAY => {
                if run.drift {
                    return false;
                }
                if now.saturating_sub(run.since) >= DRIFT {
                    run.drift = true;
                    moved.store(run.before, Ordering::Relaxed);
                    return false;
                }
            }
            _ => self.run = Some(Run { way, since: now, before: moved.load(Ordering::Relaxed), drift: false }),
        }
        moved.store(now, Ordering::Relaxed);
        true
    }
}

fn millis(clock: &Arc<dyn Clock>) -> u64 {
    clock.now().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::super::clock::ManualClock;
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Une session dont l'image est là, sans action depuis dix minutes.
    fn away() -> (Arc<ManualClock>, Arc<Presence>) {
        let clock = Arc::new(ManualClock::new());
        let p = Presence::new(clock.clone());
        p.image_shown();
        clock.advance(10 * MIN);
        assert_eq!(p.idle(), 10 * MIN);
        (clock, p)
    }

    #[test]
    fn une_action_breve_compte_toujours() {
        let acts: [(&str, fn(&Presence)); 9] = [
            ("touche", |p| p.key(0x1E, true)),
            ("bouton de manette", |p| p.pad_button(0, 1, true)),
            ("stick", |p| p.pad_axis(0, 1, 20_000)),
            ("gâchette", |p| p.pad_axis(0, 4, 9_000)),
            ("souris du jeu", |p| p.moved_by(5.0, 5.0)),
            ("molette", |p| p.wheel(0.0, 1.0)),
            ("pavé tactile", |p| (0..5).for_each(|_| p.wheel(0.0, 0.06))),
            ("clic, toucher, texte", |p| p.act()),
            ("pointeur", |p| {
                p.moved_to(1, 100.0, 100.0);
                p.moved_to(1, 100.0, 108.0);
            }),
        ];
        for (name, act) in acts {
            let (_, p) = away();
            act(&p);
            assert_eq!(p.idle(), Duration::ZERO, "{name}");
        }
    }

    #[test]
    fn une_touche_tenue_ne_compte_qu_une_fois() {
        let (clock, p) = away();
        p.key(0x1E, true);
        for _ in 0..600 {
            clock.advance(ms(100));
            p.key(0x1E, true);
        }
        assert_eq!(p.idle(), MIN, "la répétition automatique n'est pas une action");
        p.key(0x1E, false);
        assert_eq!(p.idle(), Duration::ZERO, "la relâcher en est une");
        clock.advance(MIN);
        p.key(0x1E, false);
        assert_eq!(p.idle(), MIN, "déjà relâchée");
        // Un bouton de manette et une touche de même numéro ne se confondent pas.
        p.pad_button(0, 0x1E, true);
        assert_eq!(p.idle(), Duration::ZERO);
    }

    #[test]
    fn une_manette_posee_ne_compte_pas() {
        let (clock, p) = away();
        for i in 0..20_000i32 {
            clock.advance(ms(5));
            // Tremblement, et un stick usé qui ne revient pas au centre.
            p.pad_axis(0, 0, (900 * (i % 3 - 1)) as i16);
            p.pad_axis(0, 1, (5_000 + 1_500 * (i % 2)) as i16);
        }
        assert_eq!(p.idle(), 10 * MIN + ms(100_000));
        // Lâché après avoir servi, il tremble encore : rien de plus.
        p.pad_axis(0, 0, 32_767);
        clock.advance(ms(1_500));
        p.pad_axis(0, 0, 400);
        clock.advance(MIN);
        for v in [-300, 200, 0, 500] {
            clock.advance(ms(300));
            p.pad_axis(0, 0, v);
        }
        assert_eq!(p.idle(), MIN + ms(1_200));
    }

    #[test]
    fn une_souris_posee_ne_compte_pas() {
        let (clock, p) = away();
        p.moved_to(1, 500.0, 500.0);
        for i in 0..20_000u32 {
            clock.advance(ms(8));
            let shake = f64::from(i % 3) - 1.0;
            p.moved_by(if i % 2 == 0 { 1.0 } else { -1.0 }, 0.0);
            p.moved_to(1, 500.0 + shake, 500.0 - shake);
            p.wheel(0.0, if i % 2 == 0 { 0.02 } else { -0.02 });
        }
        assert_eq!(p.idle(), 10 * MIN + ms(160_000));
    }

    #[test]
    fn un_pointeur_qui_derive_ne_compte_pas() {
        for speed in [0.4, 3.0] {
            let (clock, p) = away();
            for _ in 0..1_000 {
                clock.advance(ms(100));
                p.moved_by(speed, 0.1);
            }
            assert_eq!(p.idle(), 10 * MIN + ms(100_000), "dérive de {speed} par 100 ms");
            // Une vraie main sur la même souris : elle change de cap.
            p.moved_by(0.0, 40.0);
            assert_eq!(p.idle(), Duration::ZERO);
        }
    }

    #[test]
    fn une_derive_n_efface_pas_une_vraie_action() {
        let (clock, p) = away();
        for i in 0..100 {
            clock.advance(ms(100));
            p.moved_by(3.0, 0.0);
            if i == 20 {
                p.key(0x1E, true);
            }
        }
        assert_eq!(p.idle(), ms(7_900), "la touche tapée pendant la dérive reste comptée");
    }

    #[test]
    fn un_geste_lent_ou_long_compte() {
        // Un point toutes les 200 ms : lent, mais il avance.
        let (clock, p) = away();
        for i in 0..20 {
            clock.advance(ms(200));
            p.moved_to(1, 100.0 + f64::from(i), 100.0);
        }
        assert!(p.idle() < Duration::from_secs(4));
        // Des allers-retours pendant une minute.
        let (clock, p) = away();
        for i in 0..600 {
            clock.advance(ms(100));
            p.moved_by(if i / 10 % 2 == 0 { 8.0 } else { -8.0 }, 0.0);
        }
        assert!(p.idle() < Duration::from_secs(1));
    }

    #[test]
    fn la_position_d_avant_ne_trompe_pas() {
        let (clock, p) = away();
        p.moved_to(1, 0.0, 0.0);
        assert_eq!(p.idle(), 10 * MIN, "la première position ne dit rien");
        p.moved_to(1, 900.0, 900.0);
        clock.advance(20 * MIN);
        p.moved_to(1, 901.0, 900.0);
        assert_eq!(p.idle(), 20 * MIN, "un point de tremblement, vingt minutes plus tard");
        p.moved_to(2, 901.0, 900.0);
        assert_eq!(p.idle(), Duration::ZERO, "passer sur un autre écran");
    }

    #[test]
    fn un_chargement_long_n_est_pas_une_absence() {
        let clock = Arc::new(ManualClock::new());
        let p = Presence::new(clock.clone());
        clock.advance(40 * MIN);
        assert_eq!(p.idle(), Duration::ZERO, "pas encore d'image");
        p.image_shown();
        clock.advance(5 * MIN);
        // Coupure puis retour de l'image : la personne n'a rien fait.
        p.image_shown();
        assert_eq!(p.idle(), 5 * MIN);
    }

    #[test]
    fn une_action_leve_l_avis_et_repond_tout_de_suite() {
        let (_, p) = away();
        let told = Arc::new(AtomicU64::new(0));
        let t = told.clone();
        p.on_here(move || {
            t.fetch_add(1, Ordering::SeqCst);
        });
        p.act();
        assert_eq!(told.load(Ordering::SeqCst), 0, "aucun avis à lever");
        p.warned(7);
        assert_eq!(p.notice(), Some(7));
        p.moved_by(1.0, 0.0);
        assert_eq!(p.notice(), Some(7), "un tremblement ne vaut pas « Rester »");
        p.moved_by(30.0, 0.0);
        p.act();
        assert_eq!((p.notice(), told.load(Ordering::SeqCst)), (None, 1));
        // Le signe de vie part sans attendre, une fois.
        let start = std::time::Instant::now();
        p.nap(Duration::from_secs(30));
        assert!(start.elapsed() < Duration::from_secs(5));
        let start = std::time::Instant::now();
        p.nap(ms(40));
        assert!(start.elapsed() >= ms(35));
    }

    #[test]
    fn presque_rien_sur_le_chemin_des_entrees() {
        let p = Presence::new(Arc::new(super::super::clock::MonotonicClock::new()));
        let start = std::time::Instant::now();
        for i in 0..200_000 {
            p.moved_by(f64::from(i % 5), 1.0);
        }
        let each = start.elapsed() / 200_000;
        assert!(each < Duration::from_micros(10), "{each:?} par mouvement");
        println!("présence : {each:?} par mouvement de souris");
    }
}
