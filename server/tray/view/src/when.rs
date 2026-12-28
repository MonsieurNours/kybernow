//! Heures et durées, telles que les maquettes les écrivent.

use crate::text::tr;
use crate::{Facts, Lang};

/// « 18 h », « 18 h 30 » ; « 18:00 », « 18:30 ».
pub fn clock(lang: Lang, hour: i64, minute: i64) -> String {
    match lang {
        Lang::Fr if minute == 0 => format!("{hour} h"),
        Lang::Fr => format!("{hour} h {minute:02}"),
        Lang::En => format!("{hour}:{minute:02}"),
    }
}

/// « 34 min », « 1 h 12 », « 2 h » ; « 1 h 12 min ». Moins d'une minute : 1 min.
pub(crate) fn duration(lang: Lang, seconds: i64) -> String {
    let minutes = (seconds / 60).max(1);
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) if lang == Lang::Fr => format!("{h} h {m:02}"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// « 02:14 », « 1:02:14 », pour un enregistrement.
pub(crate) fn elapsed(seconds: i64) -> String {
    let short = format!("{:02}:{:02}", seconds % 3600 / 60, seconds % 60);
    if seconds >= 3600 { format!("{}:{short}", seconds / 3600) } else { short }
}

/// « 1:42 », pour une reprise.
pub(crate) fn countdown(seconds: i64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Facts<'_> {
    /// L'heure de l'ordinateur à cet instant.
    pub(crate) fn hour_of(&self, unix: i64) -> String {
        let local = (unix + self.offset).rem_euclid(86_400);
        clock(self.lang, local / 3600, local % 3600 / 60)
    }

    /// « il y a 12 min », « aujourd'hui », « hier », « il y a 3 jours », « il y a 2 semaines ».
    pub(crate) fn ago(&self, unix: i64) -> String {
        let t = |key: &str, n: i64| tr(self.lang, key, &[("n", &n.to_string())]);
        let elapsed = (self.now - unix).max(0);
        if elapsed < 3600 {
            return t("station.ago.minutes", (elapsed / 60).max(1));
        }
        let day = |at: i64| (at + self.offset).div_euclid(86_400);
        match day(self.now) - day(unix) {
            0 => t("station.ago.today", 0),
            1 => t("station.ago.yesterday", 0),
            days if days < 14 => t("station.ago.days", days),
            days => t("station.ago.weeks", (days + 3) / 7),
        }
    }
}
