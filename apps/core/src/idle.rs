//! Sessions inactives (docs/sessions-inactives.md) : ce que se disent l'app et
//! la Station dans le signe de vie, et les textes de l'avis et de la fin.
//!
//! La Station décide. L'app dit depuis quand la personne n'a rien fait
//! ([`crate::input::Presence`]) et si elle est prévenue ; sans cela, la
//! Station ne ferme jamais la session. Une app qui ne sait pas prévenir
//! ([`crate::session::Platform::warns_idle`]) ne dit rien.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::i18n::{Lang, tr};

/// Le délai de réponse à « Vous êtes toujours là ? ».
pub const NOTICE_SECS: u64 = 120;
/// Une action plus récente que cela : la réponse de la Station est partie avant.
pub(crate) const JUST_ACTED: std::time::Duration = std::time::Duration::from_secs(30);

/// `idle` du signe de vie, de l'app vers la Station.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct IdleReport {
    /// Depuis la dernière vraie action, en ms.
    pub ms: u64,
    /// L'avis de la Station dont la personne est prévenue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<u64>,
}

/// `idle` de la réponse. Absent : rien à dire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub(crate) struct IdleReply {
    pub id: u64,
    pub minutes: u32,
    pub ends_in: Option<u64>,
    /// Une vidéo s'enregistre : pas de décompte, la fin attend.
    pub held: bool,
    /// La session est finie.
    pub ended: bool,
}

/// Une réponse illisible (Station plus récente) ne ferme rien et ne coupe pas
/// le signe de vie.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<IdleReply>, D::Error> {
    let v = Option::<Value>::deserialize(d)?;
    Ok(v.filter(Value::is_object).and_then(|v| serde_json::from_value(v).ok()))
}

/// Qui n'a rien fait : la fin n'est pas la même.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleWho {
    /// La session se ferme ; l'ordinateur garde ses fenêtres.
    Host,
    /// L'invité part seul.
    Guest,
    /// Qui regarde (docs/comptes.md) part seul.
    Watcher,
    /// L'ordinateur est rendu.
    Borrower,
}

/// « Vous êtes toujours là ? » : l'avis à montrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleNotice {
    /// Le même tant que c'est le même avis.
    pub id: u64,
    pub who: IdleWho,
    /// {hôte}, pour un emprunt.
    pub host: String,
    /// Sans action depuis, en minutes.
    pub idle_minutes: u64,
    /// Secondes avant la fin ; `None` : elle attend l'enregistrement.
    pub ends_in: Option<u64>,
    /// La session est à l'écran ; sinon, la prévenir autrement ([`Self::away`]).
    pub visible: bool,
    /// L'ordinateur de la session, tel que l'app le nomme (vide : inconnu).
    pub computer: String,
}

impl IdleNotice {
    /// Le titre quand la session n'est pas à l'écran (notification, avis
    /// au-dessus d'une autre session) : « {ordinateur} : vous êtes toujours là ? ».
    pub fn away(&self, lang: Lang) -> String {
        if self.computer.is_empty() { self.title(lang) } else { tr(lang, "idle.away", &[("computer", &self.computer)]) }
    }

    pub fn title(&self, lang: Lang) -> String {
        tr(lang, "idle.title", &[])
    }

    pub fn text(&self, lang: Lang) -> String {
        let key = match (self.ends_in, self.who) {
            (None, _) => "idle.recording",
            (_, IdleWho::Host) => "idle.host",
            (_, IdleWho::Guest) => "idle.guest",
            (_, IdleWho::Watcher) => "idle.watcher",
            (_, IdleWho::Borrower) => "idle.borrower",
        };
        tr(lang, key, &[("time", &minutes(lang, self.idle_minutes)), ("host", &self.host)])
    }

    /// Tout ce que montre l'app, dans sa langue (ponts). `{time}` de `left` :
    /// le temps qui reste, que l'app compte chaque seconde.
    pub fn ui_json(&self, lang: Lang) -> Value {
        json!({
            "id": self.id,
            "who": self.who,
            "ends_in": self.ends_in,
            "visible": self.visible,
            "title": self.title(lang),
            "away": self.away(lang),
            "text": self.text(lang),
            "stay": tr(lang, "idle.stay", &[]),
            "left": tr(lang, "idle.left", &[]),
        })
    }
}

/// La session s'est fermée faute d'activité : ni une panne, ni l'hôte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleEnd {
    pub who: IdleWho,
    pub host: String,
    /// `None` : la Station ne l'a pas dit.
    pub minutes: Option<u32>,
}

impl IdleEnd {
    pub fn text(&self, lang: Lang) -> String {
        let who = match self.who {
            IdleWho::Host => "host",
            IdleWho::Guest | IdleWho::Watcher => "guest",
            IdleWho::Borrower => "borrower",
        };
        match self.minutes {
            Some(n) => tr(lang, &format!("idle.ended_{who}"), &[("time", &minutes(lang, n.into())), ("host", &self.host)]),
            None => tr(lang, &format!("idle.ended_{who}_soon"), &[("host", &self.host)]),
        }
    }

    /// « Revenir » : la même connexion, refaite. L'emprunteur a rendu
    /// l'ordinateur : il le redemande depuis l'accueil.
    pub fn can_come_back(&self) -> bool {
        self.who != IdleWho::Borrower
    }

    pub fn ui_json(&self, lang: Lang) -> Value {
        json!({
            "who": self.who,
            "minutes": self.minutes,
            "text": self.text(lang),
            "come_back": self.can_come_back().then(|| tr(lang, "idle.come_back", &[])),
        })
    }
}

fn minutes(lang: Lang, n: u64) -> String {
    tr(lang, if n == 1 { "idle.minute" } else { "idle.minutes" }, &[("n", &n.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(who: IdleWho, ends_in: Option<u64>) -> IdleNotice {
        IdleNotice { id: 4, who, host: "Léa".into(), idle_minutes: 28, ends_in, visible: true, computer: String::new() }
    }

    #[test]
    fn textes_de_l_avis_et_de_la_fin() {
        assert_eq!(notice(IdleWho::Host, Some(120)).text(Lang::Fr), "Rien n'a bougé depuis 28 minutes. Sans réponse, la session se ferme ; vos fenêtres restent ouvertes.".replace(" ;", "\u{202f};"));
        assert_eq!(notice(IdleWho::Borrower, Some(120)).text(Lang::En), "Nothing has moved for 28 minutes. With no answer, the computer goes back to Léa.");
        assert!(notice(IdleWho::Guest, None).text(Lang::Fr).contains("enregistre"));
        let end = |who, minutes| IdleEnd { who, host: "Léa".into(), minutes };
        assert_eq!(end(IdleWho::Host, Some(30)).text(Lang::Fr), "Session fermée après 30 minutes sans activité.");
        assert_eq!(end(IdleWho::Host, Some(30)).ui_json(Lang::En), json!({ "who": "host", "minutes": 30, "text": "Session closed after 30 minutes without activity.", "come_back": "Come back" }));
        assert_eq!(end(IdleWho::Borrower, Some(15)).ui_json(Lang::Fr)["come_back"], Value::Null);
        // Aucun texte ne laisse voir sa clé ou un paramètre oublié.
        for lang in [Lang::Fr, Lang::En] {
            for who in [IdleWho::Host, IdleWho::Guest, IdleWho::Watcher, IdleWho::Borrower] {
                for t in [notice(who, Some(1)).text(lang), notice(who, None).text(lang), end(who, Some(1)).text(lang), end(who, None).text(lang)] {
                    assert!(!t.contains("idle.") && !t.contains('{'), "{t}");
                }
            }
        }
    }

    #[test]
    fn une_reponse_inconnue_ne_ferme_rien() {
        #[derive(Deserialize)]
        struct R {
            #[serde(default, deserialize_with = "lenient")]
            idle: Option<IdleReply>,
        }
        let read = |s: &str| serde_json::from_str::<R>(s).unwrap().idle;
        assert_eq!(read("{}"), None);
        assert_eq!(read(r#"{"idle":null}"#), None);
        assert_eq!(read(r#"{"idle":"bientôt"}"#), None);
        assert_eq!(read(r#"{"idle":{"id":"x"}}"#), None);
        assert_eq!(read(r#"{"idle":{"id":3,"minutes":30,"ends_in":120,"plus":1}}"#), Some(IdleReply { id: 3, minutes: 30, ends_in: Some(120), ..Default::default() }));
    }
}
