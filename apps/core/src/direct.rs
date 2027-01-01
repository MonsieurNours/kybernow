//! La connexion directe hors de chez soi (docs/connexion-directe.md), côté
//! app : quand la chercher, quand réessayer, quand se taire. Le tunnel fait
//! le reste (sondes, mesure, bascule, retour : `kybernow_tunnel::direct`).
//!
//! Un seul pilote par tunnel ([`crate::relay::RelayTunnel::direct`]) : une
//! session et une partie PlayStation du même ordinateur partagent le chemin.
//! Il s'arrête avec le dernier qui le tient, et le canal se ferme.

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::i18n::{Lang, tr};

/// `direct` de `info` et de `prepare` ; `None` : une Station d'avant.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectInfo {
    /// Admin l'autorise, et cet appareil y a droit.
    #[serde(default)]
    pub allowed: bool,
    /// `off` (pas autorisée dans Admin), `guest`, `lent` (pendant un prêt), `relay` (le relais ne sait
    /// pas mettre en contact, ou n'est joint qu'en TCP).
    #[serde(default)]
    pub reason: Option<String>,
}

impl DirectInfo {
    pub fn allowed(&self) -> Allowed {
        match self.reason.as_deref() {
            _ if self.allowed => Allowed::Yes,
            Some("relay") => Allowed::NoRelay,
            Some("lent" | "guest") => Allowed::NotHere,
            _ => Allowed::Off,
        }
    }
}

/// Où en est la connexion directe d'une session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectState {
    /// Réglage éteint.
    #[default]
    Off,
    /// Admin ne l'autorise pas.
    NotAllowed,
    /// Les deux appareils se cherchent.
    Searching,
    /// L'image passe en direct.
    On,
    /// Ce réseau ne la permet pas : la session reste sur le relais.
    Impossible,
    /// Un chemin direct existe, le relais fait aussi bien.
    NotWorth,
    /// Elle est tombée : le relais a repris, une autre recherche suivra.
    Dropped,
    /// PyroWave : ses débits passent par le relais.
    PyroWave,
}

impl DirectState {
    /// Pour les ponts : 0 éteinte, 1 pas autorisée, 2 recherche, 3 en
    /// direct, 4 impossible ici, 5 pas mieux que le relais, 6 tombée, 7 PyroWave.
    pub fn code(self) -> i32 {
        self as i32
    }

    /// La phrase sous l'interrupteur des statistiques et des réglages ;
    /// `name` : l'ordinateur.
    pub fn text(self, lang: Lang, name: &str) -> String {
        match self {
            Self::NotAllowed => tr(lang, "relay.direct_not_allowed", &[("name", name)]),
            Self::Impossible => tr(lang, "relay.direct_impossible", &[]),
            Self::NotWorth => tr(lang, "relay.direct_not_worth", &[]),
            Self::PyroWave => tr(lang, "relay.direct_pyrowave", &[]),
            _ => tr(lang, "relay.direct_help", &[]),
        }
    }
}

/// Pourquoi une recherche n'aboutit pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Miss {
    /// La Station ne connaît pas ces routes, ou Admin ne l'autorise pas.
    NotAllowed,
    /// Pas maintenant (session pas encore connue, jeton à renouveler).
    Later,
    /// La Station espace les recherches (30 s).
    Busy,
    Impossible,
    NotWorth,
}

type Doing<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Ce que le pilote conduit : le tunnel et la Station (ou un essai).
pub(crate) trait Road: Send + Sync + 'static {
    /// Cherche, prouve, et bascule si c'est mieux ; `kbps` : le débit de l'image.
    fn connect(&self, kbps: u32) -> Doing<'_, Result<(), Miss>>;
    /// Revient au relais.
    fn leave(&self) -> Doing<'_, ()>;
    /// Coupe tout de suite (la session est finie).
    fn cut(&self);
    fn up(&self) -> bool;
    /// L'adresse que le relais nous voit : une autre veut dire un autre réseau.
    fn address(&self) -> Option<IpAddr>;
}

/// Les attentes du pilote (raccourcies dans les essais).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pace {
    look: Duration,
    /// Après une recherche sans succès : la première, la deuxième, les suivantes.
    again: [Duration; 3],
    /// Après une chute.
    after_drop: Duration,
    /// Quitté avant ce temps : l'essai a échoué, ce n'est pas une chute.
    trial: Duration,
    later: Duration,
    /// Trois chutes dans ce délai : plus rien sur ce réseau.
    window: Duration,
}

const PACE: Pace = Pace {
    look: Duration::from_millis(250),
    again: [Duration::from_secs(30), Duration::from_secs(120), Duration::from_secs(600)],
    after_drop: Duration::from_secs(30),
    trial: Duration::from_secs(8),
    later: Duration::from_secs(3),
    window: Duration::from_secs(600),
};
/// Avant de connaître le débit de l'image : celui du profil Jeu en 1080p.
const START_KBPS: u32 = 20_000;
const MAX_DROPS: usize = 3;
const MAX_LATER: u32 = 5;

/// L'interrupteur de l'app, et l'accord d'Admin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Want {
    on: bool,
    allowed: Allowed,
}

/// Ce que la Station permet ([`DirectInfo`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allowed {
    Yes,
    /// Admin ne l'autorise pas.
    Off,
    /// Pas maintenant (un prêt) : Admin n'y est pour rien.
    NotHere,
    /// Le relais ne peut pas mettre en contact : il manque, ou ne sait pas le faire.
    NoRelay,
}

/// La connexion directe d'un tunnel, tant qu'on le tient.
pub struct Pilot {
    wanted: watch::Sender<Want>,
    state: watch::Receiver<DirectState>,
    road: Arc<dyn Road>,
    kbps: Arc<AtomicU32>,
    task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for Pilot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pilot({:?})", self.state())
    }
}

impl Pilot {
    /// Dans un runtime tokio.
    pub(crate) fn start(road: Arc<dyn Road>, on: bool, allowed: Allowed, pace: Pace) -> Pilot {
        let (wanted, want) = watch::channel(Want { on, allowed });
        let (say, state) = watch::channel(DirectState::Off);
        let kbps = Arc::new(AtomicU32::new(START_KBPS));
        let task = tokio::spawn(fly(road.clone(), want, say, pace, kbps.clone()));
        Pilot { wanted, state, road, kbps, task }
    }

    pub(crate) fn standard(road: Arc<dyn Road>, on: bool, allowed: Allowed) -> Pilot {
        Self::start(road, on, allowed, PACE)
    }

    pub fn state(&self) -> DirectState {
        *self.state.borrow()
    }

    /// Le débit de l'image (bit/s), que le direct doit prouver qu'il porte.
    pub fn bitrate(&self, bits: u32) {
        self.kbps.store(bits / 1000, Ordering::Relaxed);
    }

    /// L'interrupteur : vaut tout de suite, sans arrêter l'image.
    pub fn set(&self, on: bool) {
        self.wanted.send_if_modified(|w| std::mem::replace(&mut w.on, on) != on);
    }

    /// Ce que la Station en dit, à l'ouverture puis à
    /// chaque signe de vie. Pas permis : l'app ne cherche pas, et ne donne ses
    /// adresses à personne.
    pub fn allow(&self, allowed: Allowed) {
        // Déjà en direct, la session n'a plus besoin du relais pour cela : le
        // quitter maintenant la ramènerait à un relais absent.
        if allowed == Allowed::NoRelay && self.state() == DirectState::On {
            return;
        }
        self.wanted.send_if_modified(|w| std::mem::replace(&mut w.allowed, allowed) != allowed);
    }
}

impl Drop for Pilot {
    fn drop(&mut self) {
        self.task.abort();
        self.road.cut();
    }
}

async fn fly(road: Arc<dyn Road>, mut want: watch::Receiver<Want>, say: watch::Sender<DirectState>, pace: Pace, kbps: Arc<AtomicU32>) {
    let tell = |s: DirectState| {
        say.send_if_modified(|old| std::mem::replace(old, s) != s);
    };
    loop {
        let now = *want.borrow_and_update();
        if !now.on || now.allowed != Allowed::Yes {
            tell(match now.allowed {
                _ if !now.on => DirectState::Off,
                Allowed::NotHere | Allowed::NoRelay => DirectState::Impossible,
                _ => DirectState::NotAllowed,
            });
            if want.changed().await.is_err() {
                return;
            }
            continue;
        }
        // Un réseau, une série d'essais.
        let network = road.address();
        let (mut misses, mut later, mut drops) = (0usize, 0u32, Vec::<Instant>::new());
        'network: loop {
            if !matches!(*say.borrow(), DirectState::Impossible | DirectState::NotWorth | DirectState::Dropped) {
                tell(DirectState::Searching);
            }
            let found = tokio::select! {
                r = road.connect(kbps.load(Ordering::Relaxed)) => r,
                _ = want.changed() => {
                    road.cut();
                    break 'network;
                }
            };
            let wait = match found {
                Ok(()) => {
                    tell(DirectState::On);
                    let begun = Instant::now();
                    loop {
                        tokio::select! {
                            _ = tokio::time::sleep(pace.look) => if !road.up() { break },
                            _ = want.changed() => {
                                road.leave().await;
                                break 'network;
                            }
                        }
                    }
                    if begun.elapsed() < pace.trial {
                        // Bon à la mesure, pas avec l'image : un chemin trop étroit
                        // le serait encore dans une minute.
                        tell(DirectState::NotWorth);
                        misses += 1;
                        Some(pace.again[misses.min(2)])
                    } else {
                        tell(DirectState::Dropped);
                        misses = 0;
                        let now = Instant::now();
                        drops.push(now);
                        drops.retain(|t| now.duration_since(*t) < pace.window);
                        (drops.len() < MAX_DROPS).then_some(pace.after_drop)
                    }
                }
                Err(Miss::Later) if later < MAX_LATER => {
                    later += 1;
                    Some(pace.later)
                }
                Err(Miss::Busy) => Some(pace.again[0]),
                Err(miss) => {
                    tell(match miss {
                        Miss::NotAllowed => DirectState::NotAllowed,
                        Miss::NotWorth => DirectState::NotWorth,
                        Miss::Impossible | Miss::Later | Miss::Busy => DirectState::Impossible,
                    });
                    misses += 1;
                    Some(pace.again[(misses - 1).min(2)])
                }
            };
            // Attendre, sauf si l'interrupteur ou le réseau change.
            let since = Instant::now();
            loop {
                if wait.is_some_and(|w| since.elapsed() >= w) {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(pace.look) => {}
                    r = want.changed() => {
                        if r.is_err() {
                            return;
                        }
                        break 'network;
                    }
                }
                let now = road.address();
                if now.is_some() && now != network {
                    log::info!("connexion directe : le réseau a changé, nouvelle recherche");
                    break 'network;
                }
            }
        }
    }
}

/// L'avis « l'image arrive {n} ms plus tôt » : {n} est mesuré sur l'image
/// elle-même, avant et après. Chaque avis, une fois par session.
#[derive(Debug, Default)]
pub(crate) struct Notices {
    last: DirectState,
    recent: std::collections::VecDeque<f64>,
    /// Latence d'avant la bascule, et les secondes mesurées depuis.
    before: Option<(f64, Vec<f64>)>,
    said_on: bool,
    said_back: bool,
}

fn median(v: &[f64]) -> Option<f64> {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

impl Notices {
    /// À chaque changement d'état ; rend l'avis du retour au relais.
    pub fn state(&mut self, now: DirectState, lang: Lang) -> Option<String> {
        let was = std::mem::replace(&mut self.last, now);
        if now == DirectState::On && was != DirectState::On {
            let recent: Vec<f64> = self.recent.iter().copied().collect();
            // Pas encore d'image mesurée : rien à comparer, donc rien à dire.
            self.before = median(&recent).filter(|_| recent.len() >= 2 && !self.said_on).map(|b| (b, Vec::new()));
            return None;
        }
        if was == DirectState::On && now != DirectState::On {
            self.before = None;
            return (!std::mem::replace(&mut self.said_back, true)).then(|| tr(lang, "relay.direct_back", &[]));
        }
        None
    }

    /// La latence médiane de la dernière seconde ; rend l'avis du direct.
    pub fn second(&mut self, latency: Option<f64>, lang: Lang) -> Option<String> {
        let ms = latency.filter(|l| l.is_finite() && *l > 0.0)?;
        self.recent.push_back(ms);
        if self.recent.len() > 3 {
            self.recent.pop_front();
        }
        let (before, after) = self.before.as_mut()?;
        after.push(ms);
        // La première seconde mêle les deux chemins.
        if after.len() < 3 {
            return None;
        }
        let gain = (*before - median(&after[1..])?).round();
        self.before = None;
        if gain < 1.0 {
            return None;
        }
        self.said_on = true;
        Some(tr(lang, "relay.direct_on", &[("n", &format!("{gain:.0}"))]))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;

    use super::*;

    const FAST: Pace = Pace {
        look: Duration::from_millis(5),
        again: [Duration::from_millis(60), Duration::from_millis(120), Duration::from_millis(2000)],
        after_drop: Duration::from_millis(30),
        trial: Duration::from_millis(40),
        later: Duration::from_millis(10),
        window: Duration::from_secs(60),
    };

    struct Fake {
        answers: Mutex<Vec<Result<(), Miss>>>,
        tries: AtomicU32,
        kbps: AtomicU32,
        up: AtomicBool,
        left: AtomicU32,
        cut: AtomicU32,
        address: Mutex<IpAddr>,
    }

    impl Fake {
        fn new(answers: &[Result<(), Miss>]) -> Arc<Fake> {
            let mut answers = answers.to_vec();
            answers.reverse();
            Arc::new(Fake {
                answers: Mutex::new(answers),
                tries: AtomicU32::new(0),
                kbps: AtomicU32::new(0),
                up: AtomicBool::new(false),
                left: AtomicU32::new(0),
                cut: AtomicU32::new(0),
                address: Mutex::new("90.2.2.2".parse().unwrap()),
            })
        }

        fn tries(&self) -> u32 {
            self.tries.load(Ordering::SeqCst)
        }
    }

    impl Road for Fake {
        fn connect(&self, kbps: u32) -> Doing<'_, Result<(), Miss>> {
            Box::pin(async move {
                self.kbps.store(kbps, Ordering::SeqCst);
                self.tries.fetch_add(1, Ordering::SeqCst);
                let mut a = self.answers.lock().unwrap();
                // La dernière réponse se répète.
                let r = if a.len() > 1 { a.pop().unwrap() } else { a[0] };
                self.up.store(r.is_ok(), Ordering::SeqCst);
                r
            })
        }
        fn leave(&self) -> Doing<'_, ()> {
            Box::pin(async {
                self.left.fetch_add(1, Ordering::SeqCst);
                self.up.store(false, Ordering::SeqCst);
            })
        }
        fn cut(&self) {
            self.cut.fetch_add(1, Ordering::SeqCst);
        }
        fn up(&self) -> bool {
            self.up.load(Ordering::SeqCst)
        }
        fn address(&self) -> Option<IpAddr> {
            Some(*self.address.lock().unwrap())
        }
    }

    async fn reaches(p: &Pilot, want: DirectState) {
        let mut s = p.state.clone();
        tokio::time::timeout(Duration::from_secs(5), s.wait_for(|s| *s == want)).await.unwrap_or_else(|_| panic!("jamais {want:?}, resté {:?}", p.state())).unwrap();
    }

    async fn pause(ms: u64) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    #[tokio::test]
    async fn eteinte_rien_ne_cherche_puis_l_interrupteur_vaut_tout_de_suite() {
        let road = Fake::new(&[Ok(())]);
        let p = Pilot::start(road.clone(), false, Allowed::Yes, FAST);
        pause(80).await;
        assert_eq!((p.state(), road.tries()), (DirectState::Off, 0));
        p.bitrate(60_000_000);
        p.set(true);
        reaches(&p, DirectState::On).await;
        assert_eq!(road.kbps.load(Ordering::SeqCst), 60_000, "le débit de l'image du moment");
        p.set(false);
        reaches(&p, DirectState::Off).await;
        assert_eq!(road.left.load(Ordering::SeqCst), 1, "retour voulu");
        p.set(true);
        reaches(&p, DirectState::On).await;
        drop(p);
        assert_eq!(road.cut.load(Ordering::SeqCst), 1, "la session finie, le canal se ferme");
    }

    #[tokio::test]
    async fn les_essais_s_espacent_et_un_autre_reseau_repart_de_zero() {
        let road = Fake::new(&[Err(Miss::Impossible)]);
        let p = Pilot::start(road.clone(), true, Allowed::Yes, FAST);
        reaches(&p, DirectState::Impossible).await;
        pause(500).await;
        assert_eq!(road.tries(), 3, "puis la longue attente");
        assert_eq!(p.state(), DirectState::Impossible, "sans « recherche » qui clignote");
        *road.address.lock().unwrap() = "37.3.3.3".parse().unwrap();
        pause(50).await;
        assert_eq!(road.tries(), 4);
    }

    #[tokio::test]
    async fn trois_chutes_et_la_session_reste_au_relais() {
        let road = Fake::new(&[Ok(())]);
        let p = Pilot::start(road.clone(), true, Allowed::Yes, FAST);
        for _ in 0..3 {
            reaches(&p, DirectState::On).await;
            pause(60).await;
            road.up.store(false, Ordering::SeqCst);
            reaches(&p, DirectState::Dropped).await;
        }
        pause(300).await;
        assert_eq!((road.tries(), p.state()), (3, DirectState::Dropped));
    }

    /// Pas permis dans Admin : aucune recherche, donc aucune adresse donnée ;
    /// l'accord et son retrait valent en cours de session.
    #[tokio::test]
    async fn rien_ne_part_sans_l_accord_d_admin() {
        let road = Fake::new(&[Ok(())]);
        let p = Pilot::start(road.clone(), true, Allowed::Off, FAST);
        reaches(&p, DirectState::NotAllowed).await;
        pause(60).await;
        assert_eq!(road.tries(), 0);
        p.allow(Allowed::Yes);
        reaches(&p, DirectState::On).await;
        assert_eq!(road.tries(), 1);
        p.allow(Allowed::Off);
        reaches(&p, DirectState::NotAllowed).await;
        pause(60).await;
        assert_eq!(road.tries(), 1);
        // Un prêt, un relais qui ne sait pas : ce n'est pas un refus d'Admin.
        let lent = DirectInfo { allowed: false, reason: Some("lent".into()) };
        p.allow(lent.allowed());
        reaches(&p, DirectState::Impossible).await;
        p.set(false);
        reaches(&p, DirectState::Off).await;
    }

    /// Le relais manque quinze signes de vie de suite : la session reste en direct.
    /// Ce qu'Admin retire, lui, vaut au premier.
    #[tokio::test]
    async fn sans_relais_la_session_reste_en_direct() {
        let said = |reason: Option<&str>| DirectInfo { allowed: reason.is_none(), reason: reason.map(Into::into) }.allowed();
        for (cut, state) in [("off", DirectState::NotAllowed), ("lent", DirectState::Impossible), ("guest", DirectState::Impossible)] {
            let road = Fake::new(&[Ok(())]);
            let p = Pilot::start(road.clone(), true, said(None), FAST);
            reaches(&p, DirectState::On).await;
            for _ in 0..15 {
                p.allow(said(Some("relay")));
                pause(5).await;
                assert_eq!((p.state(), road.tries()), (DirectState::On, 1));
            }
            p.allow(said(Some(cut)));
            reaches(&p, state).await;
        }
        // Pas encore en direct : rien ne se cherche.
        let road = Fake::new(&[Ok(())]);
        let p = Pilot::start(road.clone(), true, said(Some("relay")), FAST);
        reaches(&p, DirectState::Impossible).await;
        pause(60).await;
        assert_eq!(road.tries(), 0);
    }

    /// Bon à la mesure, quitté dès les premières secondes : on n'insiste pas.
    #[tokio::test]
    async fn un_essai_rate_s_espace() {
        let road = Fake::new(&[Ok(())]);
        let p = Pilot::start(road.clone(), true, Allowed::Yes, FAST);
        reaches(&p, DirectState::On).await;
        road.up.store(false, Ordering::SeqCst);
        reaches(&p, DirectState::NotWorth).await;
        pause(70).await;
        assert_eq!(road.tries(), 1, "pas après 30 ms, comme pour une chute");
        reaches(&p, DirectState::On).await;
        road.up.store(false, Ordering::SeqCst);
        reaches(&p, DirectState::NotWorth).await;
        pause(500).await;
        assert_eq!(road.tries(), 2, "puis la longue attente");
    }

    #[tokio::test]
    async fn pas_encore_puis_oui() {
        let road = Fake::new(&[Err(Miss::Later), Err(Miss::Busy), Ok(())]);
        let p = Pilot::start(road.clone(), true, Allowed::Yes, FAST);
        reaches(&p, DirectState::On).await;
        assert_eq!(road.tries(), 3);
        let road = Fake::new(&[Err(Miss::NotAllowed)]);
        let p = Pilot::start(road, true, Allowed::Yes, FAST);
        reaches(&p, DirectState::NotAllowed).await;
    }

    #[test]
    fn le_gain_annonce_est_celui_de_l_image() {
        let mut n = Notices::default();
        for l in [31.0, 30.0, 32.0] {
            assert_eq!(n.second(Some(l), Lang::Fr), None);
        }
        assert_eq!(n.state(DirectState::On, Lang::Fr), None);
        assert_eq!(n.second(Some(25.0), Lang::Fr), None);
        assert_eq!(n.second(None, Lang::Fr), None);
        assert_eq!(n.second(Some(14.0), Lang::Fr), None);
        let said = n.second(Some(14.4), Lang::Fr).expect("un avis");
        assert!(said.contains("17"), "{said}");
        // Une seule fois, chacun.
        assert!(n.state(DirectState::Dropped, Lang::Fr).is_some());
        assert_eq!(n.state(DirectState::On, Lang::Fr), None);
        for _ in 0..5 {
            assert_eq!(n.second(Some(10.0), Lang::Fr), None);
        }
        assert_eq!(n.state(DirectState::Off, Lang::Fr), None);
    }

    #[test]
    fn un_gain_invisible_ne_se_dit_pas() {
        let mut n = Notices::default();
        for _ in 0..3 {
            n.second(Some(20.0), Lang::Fr);
        }
        n.state(DirectState::On, Lang::Fr);
        for _ in 0..5 {
            assert_eq!(n.second(Some(19.6), Lang::Fr), None);
        }
        // Sans image mesurée avant : rien non plus.
        let mut n = Notices::default();
        n.state(DirectState::On, Lang::Fr);
        for _ in 0..5 {
            assert_eq!(n.second(Some(5.0), Lang::Fr), None);
        }
    }
}
