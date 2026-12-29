//! Sessions inactives (docs/sessions-inactives.md) : une session oubliée se
//! ferme d'elle-même. La Station décide, à chaque signe de vie, d'après ce que
//! dit l'app : depuis quand la personne n'a rien fait, et si elle est prévenue.
//!
//! Personne n'est coupé par surprise. Le décompte n'avance que pendant que
//! l'app dit la personne prévenue et donne signe de vie : une app d'avant, qui ne dit
//! rien, n'est jamais fermée ; une coupure, une veille ou une Station qui
//! redémarre le font repartir de deux minutes entières. L'heure de
//! l'ordinateur ne compte pas (`Instant`).
//!
//! Chacun répond pour soi : l'hôte ferme sa session, un invité part seul, un
//! emprunteur rend l'ordinateur. Rien n'est gardé ni écrit de ce que fait la
//! personne ; le journal dit l'avis et la fin.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::activity::HEARTBEAT_GRACE;

/// « Vous êtes toujours là ? » : le temps de répondre.
pub const NOTICE: Duration = Duration::from_secs(120);
/// Les durées proposées, en minutes ; 0 : jamais.
pub const CHOICES: [u32; 4] = [0, 15, 30, 60];
/// Sans signe de vie depuis ce temps, oublié.
const FORGET: Duration = Duration::from_secs(180);

/// `[idle]` de kyber-admin.toml.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct IdleSettings {
    /// « Sessions inactives » : 0 (jamais, au départ), 15, 30 ou 60.
    #[serde(default)]
    pub minutes: u32,
}

/// Ce que dit l'app. Illisible, ou absent (une app qui ne sait pas prévenir) :
/// sa session n'est jamais fermée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Report {
    /// Depuis la dernière vraie action, en ms.
    pub ms: u64,
    /// L'avis dont la personne est prévenue.
    #[serde(default)]
    shown: Option<u64>,
}

pub fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Report>, D::Error> {
    let v = Option::<Value>::deserialize(d)?;
    Ok(v.and_then(|v| serde_json::from_value(v).ok()))
}

/// Ce qui retient la fin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Nothing,
    /// Une vidéo s'enregistre : l'avis le dit, la fin attend.
    Recording,
    /// Des invités sont là : ils partent d'abord, chacun de son côté.
    Guests,
}

/// La réponse (`idle` du signe de vie).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    Nothing,
    Notice { id: u64, minutes: u32, ends_in: u64 },
    Held { id: u64, minutes: u32 },
    Ended { minutes: u32 },
}

impl Say {
    pub fn to_json(self) -> Option<Value> {
        match self {
            Say::Nothing => None,
            Say::Notice { id, minutes, ends_in } => Some(json!({ "id": id, "minutes": minutes, "ends_in": ends_in })),
            Say::Held { id, minutes } => Some(json!({ "id": id, "minutes": minutes, "held": true })),
            Say::Ended { minutes } => Some(json!({ "minutes": minutes, "ended": true })),
        }
    }

    pub fn ended(self) -> bool {
        matches!(self, Say::Ended { .. })
    }
}

struct Watched {
    last: Instant,
    notice: Option<Notice>,
    ended: Option<u32>,
}

struct Notice {
    id: u64,
    left: Duration,
    held: bool,
}

#[derive(Default)]
pub struct Idle {
    watched: Mutex<HashMap<String, Watched>>,
    ids: AtomicU64,
    /// Essais : l'heure avancée à la main.
    #[cfg(test)]
    pub ahead: Mutex<Duration>,
}

impl Idle {
    #[cfg(not(test))]
    fn now(&self) -> Instant {
        Instant::now()
    }

    #[cfg(test)]
    fn now(&self) -> Instant {
        Instant::now() + *self.ahead.lock().unwrap()
    }

    /// Un signe de vie de `who` à l'instant `now`, avec la durée réglée.
    pub fn beat(&self, who: &str, now: Instant, minutes: u32, report: Option<Report>, hold: Hold) -> Say {
        let mut watched = self.watched.lock().unwrap();
        watched.retain(|_, w| now.saturating_duration_since(w.last) < FORGET);
        let w = watched.entry(who.to_owned()).or_insert(Watched { last: now, notice: None, ended: None });
        let since = now.saturating_duration_since(std::mem::replace(&mut w.last, now));
        // Déjà finie : redit, la première réponse a pu se perdre.
        if let Some(minutes) = w.ended {
            return Say::Ended { minutes };
        }
        let limit = Duration::from_secs(u64::from(minutes) * 60);
        let away = report.filter(|r| minutes > 0 && hold != Hold::Guests && Duration::from_millis(r.ms) + NOTICE >= limit);
        let Some(report) = away else {
            w.notice = None;
            return Say::Nothing;
        };
        let held = hold == Hold::Recording;
        // Un avis neuf : le premier, après un enregistrement, ou après une
        // coupure pendant laquelle personne ne pouvait répondre.
        let fresh = || Notice { id: self.ids.fetch_add(1, Ordering::Relaxed) + 1, left: NOTICE, held };
        let n = w.notice.get_or_insert_with(fresh);
        if n.held != held || since > HEARTBEAT_GRACE {
            *n = fresh();
        }
        if held {
            return Say::Held { id: n.id, minutes };
        }
        if report.shown == Some(n.id) {
            n.left = n.left.saturating_sub(since);
            if n.left.is_zero() {
                w.ended = Some(minutes);
                return Say::Ended { minutes };
            }
        }
        Say::Notice { id: n.id, minutes, ends_in: n.left.as_secs_f64().ceil() as u64 }
    }

    /// `who` vient d'être fermé faute d'activité : la durée réglée.
    pub fn ended(&self, who: &str) -> Say {
        self.watched.lock().unwrap().get(who).and_then(|w| w.ended).map_or(Say::Nothing, |minutes| Say::Ended { minutes })
    }
}

/// La durée réglée, 0 : jamais (aussi une valeur écrite à la main que l'on ne propose pas).
pub fn minutes(s: &AppState) -> u32 {
    Some(s.settings.lock().unwrap().idle.minutes).filter(|m| CHOICES.contains(m)).unwrap_or(0)
}

/// Le signe de vie de `who` (`host:…`, `guest:…`, `lend:…`), et le journal.
pub fn beat(s: &AppState, who: &str, report: Option<Report>, hold: Hold) -> Say {
    s.idle.beat(who, s.idle.now(), minutes(s), report, hold)
}

/// Une vidéo s'enregistre-t-elle ?
pub fn host_hold(s: &AppState) -> Hold {
    if s.share.guest_count() > 0 {
        Hold::Guests
    } else if s.recording.active() {
        Hold::Recording
    } else {
        Hold::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60;

    /// Une app qui donne signe de vie toutes les 5 s, dont la personne ne fait
    /// plus rien, et qui montre ce que la Station lui dit de montrer.
    struct App {
        idle: Idle,
        now: Instant,
        away: Duration,
        shown: Option<u64>,
        shows: bool,
    }

    impl App {
        fn new() -> App {
            App { idle: Idle::default(), now: Instant::now(), away: Duration::ZERO, shown: None, shows: true }
        }

        fn pass(&mut self, secs: u64) {
            self.now += Duration::from_secs(secs);
            self.away += Duration::from_secs(secs);
        }

        fn beat(&mut self, minutes: u32, hold: Hold) -> Say {
            self.pass(5);
            let report = Report { ms: self.away.as_millis() as u64, shown: self.shown };
            let say = self.idle.beat("host:1:mac", self.now, minutes, Some(report), hold);
            self.shown = match say {
                Say::Notice { id, .. } | Say::Held { id, .. } if self.shows => Some(id),
                _ => None,
            };
            say
        }

        /// Des signes de vie pendant `secs` ; le dernier.
        fn during(&mut self, secs: u64, minutes: u32, hold: Hold) -> Say {
            (0..secs / 5).map(|_| self.beat(minutes, hold)).last().unwrap()
        }
    }

    #[test]
    fn l_avis_puis_la_fin() {
        for minutes in [15, 30, 60] {
            let mut app = App::new();
            let quiet = u64::from(minutes) * MIN - 120 - 5;
            assert_eq!(app.during(quiet, minutes, Hold::Nothing), Say::Nothing);
            assert!(matches!(app.beat(minutes, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
            assert!(matches!(app.beat(minutes, Hold::Nothing), Say::Notice { ends_in: 115, .. }));
            assert!(matches!(app.during(110, minutes, Hold::Nothing), Say::Notice { ends_in: 5, .. }));
            assert_eq!(app.beat(minutes, Hold::Nothing), Say::Ended { minutes });
            assert_eq!(app.away, Duration::from_secs(u64::from(minutes) * MIN), "à l'heure dite");
            // La réponse a pu se perdre : redite, même si la personne revient.
            app.away = Duration::ZERO;
            assert_eq!(app.beat(minutes, Hold::Nothing), Say::Ended { minutes });
            assert_eq!(app.idle.ended("host:1:mac"), Say::Ended { minutes });
        }
    }

    #[test]
    fn jamais_au_depart() {
        assert_eq!(IdleSettings::default().minutes, 0);
        let mut app = App::new();
        assert_eq!(app.during(24 * 60 * MIN, 0, Hold::Nothing), Say::Nothing);
    }

    #[test]
    fn une_app_d_avant_n_est_jamais_coupee() {
        // Pas de champ, ou un champ que l'on ne lit pas.
        #[derive(Deserialize)]
        struct Body {
            #[serde(default, deserialize_with = "lenient")]
            idle: Option<Report>,
        }
        let read = |s: &str| serde_json::from_str::<Body>(s).unwrap().idle;
        for body in ["{}", r#"{"idle":null}"#, r#"{"idle":true}"#, r#"{"idle":{"ms":-1}}"#] {
            assert_eq!(read(body), None, "{body}");
        }
        assert_eq!(read(r#"{"idle":{"ms":7,"shown":2,"plus":1}}"#), Some(Report { ms: 7, shown: Some(2) }));
        let (idle, start) = (Idle::default(), Instant::now());
        for i in 0..5_000 {
            assert_eq!(idle.beat("host:1:mac", start + Duration::from_secs(5 * i), 15, None, Hold::Nothing), Say::Nothing);
        }
        // Une app qui le mesure mais n'a pas montré l'avis : prévenue sans fin, jamais coupée.
        let mut app = App { shows: false, ..App::new() };
        assert!(matches!(app.during(3 * 60 * MIN, 15, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
    }

    #[test]
    fn une_action_leve_l_avis() {
        let mut app = App::new();
        app.during(29 * MIN + 55, 30, Hold::Nothing);
        // Une seconde avant la fin.
        app.away = Duration::ZERO;
        assert_eq!(app.beat(30, Hold::Nothing), Say::Nothing);
        assert_eq!(app.during(27 * MIN, 30, Hold::Nothing), Say::Nothing, "on repart de zéro");
        assert!(matches!(app.during(MIN, 30, Hold::Nothing), Say::Notice { ends_in: 115, .. }));
    }

    #[test]
    fn coupure_et_veille_rendent_les_deux_minutes() {
        let mut app = App::new();
        let Say::Notice { id: first, ends_in: 5, .. } = app.during(29 * MIN + 55, 30, Hold::Nothing) else { panic!() };
        // Une coupure d'une heure (réseau, veille de l'ordinateur ou de l'appareil).
        app.pass(60);
        let Say::Notice { id, ends_in: 120, .. } = app.beat(30, Hold::Nothing) else { panic!("un avis neuf") };
        assert_ne!(id, first);
        // Un signe de vie manqué ne la rend pas : l'avis est resté à l'écran.
        app.pass(5);
        assert!(matches!(app.beat(30, Hold::Nothing), Say::Notice { ends_in: 110, .. }));
        // Oublié longtemps : comme neuf.
        app.pass(3_600);
        assert!(matches!(app.beat(30, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
    }

    #[test]
    fn un_enregistrement_repousse_la_fin() {
        let mut app = App::new();
        assert!(matches!(app.during(3 * 60 * MIN, 30, Hold::Recording), Say::Held { minutes: 30, .. }));
        // Fini : l'avis et ses deux minutes entières.
        assert!(matches!(app.beat(30, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
        // Relancé pendant le décompte : la fin attend de nouveau.
        app.during(MIN, 30, Hold::Nothing);
        assert!(matches!(app.beat(30, Hold::Recording), Say::Held { .. }));
        assert!(matches!(app.beat(30, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
        assert_eq!(app.during(120, 30, Hold::Nothing), Say::Ended { minutes: 30 });
    }

    #[test]
    fn les_invites_partent_d_abord() {
        let mut app = App::new();
        assert_eq!(app.during(3 * 60 * MIN, 15, Hold::Guests), Say::Nothing);
        assert!(matches!(app.beat(15, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
    }

    #[test]
    fn reglage_change_en_pleine_session() {
        let mut app = App::new();
        app.during(20 * MIN, 60, Hold::Nothing);
        // Raccourci sous le temps déjà passé : prévenu, avec ses deux minutes.
        assert!(matches!(app.beat(15, Hold::Nothing), Say::Notice { ends_in: 120, minutes: 15, .. }));
        app.during(MIN, 15, Hold::Nothing);
        // Rallongé, ou « Jamais » : l'avis s'en va.
        assert_eq!(app.beat(60, Hold::Nothing), Say::Nothing);
        app.beat(15, Hold::Nothing);
        assert_eq!(app.beat(0, Hold::Nothing), Say::Nothing);
        assert!(matches!(app.beat(15, Hold::Nothing), Say::Notice { ends_in: 120, .. }));
    }

    #[test]
    fn chacun_pour_soi_et_rien_ne_s_accumule() {
        let (idle, now) = (Idle::default(), Instant::now());
        let away = Some(Report { ms: 3_600_000, shown: None });
        for i in 0..50 {
            idle.beat(&format!("guest:{i}"), now, 30, away, Hold::Nothing);
        }
        assert_eq!(idle.beat("guest:actif", now, 30, Some(Report { ms: 0, shown: Some(1) }), Hold::Nothing), Say::Nothing);
        idle.beat("host:1:mac", now + FORGET, 30, away, Hold::Nothing);
        assert_eq!(idle.watched.lock().unwrap().len(), 1);
    }
}
