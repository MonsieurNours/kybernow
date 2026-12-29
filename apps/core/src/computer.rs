//! « L'ordinateur », vu d'un appareil de confiance (docs/droits.md) : ce que
//! la Station laisse faire à cet appareil ([`Access`], dans [`Info::access`]),
//! et les réglages du quotidien (`/api/computer/*`).
//!
//! La Station décide seule. L'app lit [`Info::settings_access`] pour montrer
//! ses rubriques ouvertes, ou verrouillées avec la raison ; un refus arrivé
//! entre-temps (droit retiré, prêt commencé) revient en [`SettingsError`], qui
//! dit la même chose. Tout ce qui manque vaut non : une Station d'avant les
//! rôles n'ouvre aucun réglage, et garde ce qu'elle permettait déjà
//! (redémarrer, mettre à jour).

use std::time::Duration;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use crate::console::{Answer, Console, ConsoleError, Info};
use crate::i18n::{self, Lang, tr};
use crate::lend::ProposedDuration;

pub mod bridge;
mod files;

pub use files::Download;

/// Le rôle de cet appareil sur la Station.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Ajouté par une invitation : sa session, jusqu'à l'échéance.
    Invited,
    /// Il se connecte. Aussi un rôle que cette app ne connaît pas.
    #[default]
    Added,
    /// Ajouté avant les rôles : comme avant, en attendant une réponse dans Admin.
    Legacy,
    Trusted,
}

impl<'de> Deserialize<'de> for Role {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Value::deserialize(d)?.as_str() {
            Some("invited") => Role::Invited,
            Some("legacy") => Role::Legacy,
            Some("trusted") => Role::Trusted,
            _ => Role::Added,
        })
    }
}

/// `access` de `GET /api/stream/info` : ce que cet appareil peut faire
/// maintenant, par ce chemin (sur le réseau, ou par le relais).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize, Default)]
#[serde(default)]
pub struct Access {
    pub role: Role,
    /// Lire et changer les réglages de l'ordinateur.
    pub settings: bool,
    pub restart: bool,
    pub update: bool,
    /// Prêter l'ordinateur, le reprendre.
    pub lend: bool,
    /// Rendre un autre appareil de confiance (sur le réseau de l'ordinateur).
    pub trust: bool,
    /// Réglages lisibles mais figés : `lent` pendant un prêt.
    pub locked: Option<String>,
    /// Échéance de l'invitation (secondes Unix).
    pub until: Option<u64>,
}

/// Où en sont les réglages de l'ordinateur pour cet appareil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAccess {
    Open,
    /// À lire seulement : l'ordinateur est prêté.
    Lent,
    /// Appareil ajouté, ou d'avant les rôles : à rendre de confiance dans Admin.
    NotTrusted,
    /// Ajouté par une invitation : il ne peut pas l'être.
    Invited,
    /// La Station est plus ancienne que ces réglages.
    StationTooOld,
}

impl SettingsAccess {
    /// Nom stable, pour les ponts des apps.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Lent => "lent",
            Self::NotTrusted => "not_trusted",
            Self::Invited => "invited",
            Self::StationTooOld => "station_too_old",
        }
    }

    /// Pourquoi les rubriques sont verrouillées ; vide si elles sont ouvertes.
    pub fn text(self, lang: Lang) -> String {
        match self {
            Self::Open => String::new(),
            other => tr(lang, &format!("computer.{}", other.kind()), &[]),
        }
    }
}

impl Info {
    pub fn settings_access(&self) -> SettingsAccess {
        match &self.access {
            None => SettingsAccess::StationTooOld,
            Some(a) if a.settings && a.locked.is_some() => SettingsAccess::Lent,
            Some(a) if a.settings => SettingsAccess::Open,
            Some(a) if a.role == Role::Invited => SettingsAccess::Invited,
            Some(_) => SettingsAccess::NotTrusted,
        }
    }

    /// « Redémarrer la Station » : une Station d'avant les rôles le permet à
    /// tout appareil (elle répond elle-même), si elle connaît la commande.
    pub fn can_restart(&self) -> bool {
        self.access.as_ref().map_or(self.station.is_some(), |a| a.restart)
    }

    pub fn can_update(&self) -> bool {
        self.access.as_ref().map_or(self.station.is_some(), |a| a.update)
    }

    /// Prêter l'ordinateur depuis cet appareil.
    pub fn can_lend(&self) -> bool {
        self.lend.as_ref().is_some_and(|l| l.available) && self.access.as_ref().is_none_or(|a| a.lend)
    }
}

/// « Veille et réveil », « Général » : ce que dit `GET /api/computer`. `None` :
/// ce réglage n'existe pas sur cette Station, l'app ne le montre pas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Power {
    /// « Rester éveillé pendant une session ».
    pub stay_awake: Option<bool>,
    /// « Démarrer la Station avec l'ordinateur ».
    pub start_with_computer: Option<bool>,
    /// « Sessions inactives » (docs/sessions-inactives.md) : 0 (jamais), 15,
    /// 30 ou 60 minutes.
    pub idle_minutes: Option<u32>,
}

impl Power {
    /// D'après la réponse de [`Console::computer`], ou d'un changement.
    pub fn read(computer: &Value) -> Power {
        Power {
            stay_awake: computer["awake"]["session"].as_bool(),
            start_with_computer: computer["startup"]["with_computer"].as_bool(),
            idle_minutes: computer["idle"]["minutes"].as_u64().and_then(|m| m.try_into().ok()),
        }
    }
}

/// Le réveil entre ordinateurs, dans « Veille et réveil » (docs/reveil.md) :
/// `waking` de `GET /api/computer`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Waking {
    /// Cet ordinateur, tel que les autres le désignent.
    pub id: String,
    /// « Peut réveiller vos autres ordinateurs ».
    pub others: bool,
    /// « Réveillé par… » : un ordinateur de `computers`, ou `None`, Auto.
    pub by: Option<String>,
    pub computers: Vec<WakingComputer>,
    /// « Oublier » : ils ne reviennent que si une personne les reprend
    /// ([`Console::set_wakes`], vrai).
    pub forgotten: Vec<ForgottenComputer>,
    pub last: Option<LastWake>,
}

/// Un autre ordinateur, présenté à celui-ci.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct WakingComputer {
    pub id: String,
    pub name: String,
    /// « {name} peut être réveillé d'ici ».
    pub allowed: bool,
    /// Il a dit à cet ordinateur comment le réveiller.
    pub from_here: bool,
    /// Il peut réveiller cet ordinateur ; sinon, pourquoi : `not_seen`,
    /// `unreachable`, `off`, `not_allowed`, `other_network`, `other_chosen`, `card`, `too_old`.
    pub wakes_this: bool,
    pub code: Option<String>,
}

/// Un ordinateur oublié.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ForgottenComputer {
    pub id: String,
    pub name: String,
}

/// La dernière demande envoyée par cet ordinateur.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LastWake {
    pub id: String,
    pub name: String,
    /// L'appareil qui l'a demandée.
    pub by: String,
    pub at: u64,
    /// Revenu en ligne après ce temps (secondes) ; `None` : pas (encore) revenu.
    pub back_after: Option<u64>,
}

impl Waking {
    /// `None` : cette Station ne le connaît pas, l'app ne montre pas ces réglages.
    pub fn read(computer: &Value) -> Option<Waking> {
        serde_json::from_value(computer.get("waking")?.clone()).ok().filter(|w: &Waking| !w.id.is_empty())
    }
}

/// À montrer avant de couper « Démarrer la Station avec l'ordinateur » :
/// l'ordinateur ne sera plus joignable à distance une fois éteint puis rallumé.
pub fn startup_off_warning(lang: Lang) -> String {
    tr(lang, "computer.startup_off", &[])
}

/// « Durée proposée » du prêt, dans la rubrique `lend` de `GET /api/computer`.
pub fn proposed_duration(computer: &Value) -> Option<ProposedDuration> {
    serde_json::from_value(computer["lend"].get("duration")?.clone()).ok()
}

/// Refus d'un réglage de l'ordinateur.
#[derive(Debug)]
pub enum SettingsError {
    /// Cet appareil n'est pas de confiance, ou ne l'est plus : relire `info`.
    NotTrusted { message: String },
    /// Le compte KyberNow n'administre pas cet ordinateur.
    NoRight { message: String },
    /// L'ordinateur est prêté : rien ne change avant la fin du prêt.
    Lent { message: String },
    /// Quelqu'un s'en sert (son nom, si la Station le donne).
    InSession { device: Option<String>, message: String },
    /// À faire sur le réseau de l'ordinateur, ou dans Admin.
    Elsewhere { message: String },
    /// À confirmer d'abord : `message` dit ce que cela change.
    Confirm { message: String },
    /// Valeur refusée, ou chose qui n'existe plus : rien n'a changé.
    Invalid { message: String },
    /// Trop d'essais depuis cette adresse.
    TooSoon { seconds: Option<u64>, message: String },
    /// La Station ne connaît pas ce réglage.
    StationTooOld,
    /// Le reste : Admin injoignable, compte refusé, échec.
    Other(ConsoleError),
}

impl SettingsError {
    pub fn text(&self, lang: Lang) -> String {
        match self {
            Self::NotTrusted { message }
            | Self::NoRight { message }
            | Self::Lent { message }
            | Self::InSession { message, .. }
            | Self::Elsewhere { message }
            | Self::Confirm { message }
            | Self::Invalid { message }
            | Self::TooSoon { message, .. } => message.clone(),
            Self::StationTooOld => SettingsAccess::StationTooOld.text(lang),
            Self::Other(e) => e.text(lang),
        }
    }

    /// Nom stable, pour les ponts des apps.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotTrusted { .. } => "not_trusted",
            Self::NoRight { .. } => "no_right",
            Self::Lent { .. } => "lent",
            Self::InSession { .. } => "in_session",
            Self::Elsewhere { .. } => "elsewhere",
            Self::Confirm { .. } => "confirm",
            Self::Invalid { .. } => "invalid",
            Self::TooSoon { .. } => "too_soon",
            Self::StationTooOld => "station_too_old",
            Self::Other(_) => "other",
        }
    }

    /// Le droit manque : l'app relit `info` et verrouille ses rubriques.
    pub fn is_access(&self) -> bool {
        matches!(self, Self::NotTrusted { .. } | Self::NoRight { .. } | Self::StationTooOld)
    }

    /// D'après le statut et le corps (`error`, `code`, `device`, `retry_after`).
    fn from_reply(status: u16, body: Value, retry_after: Option<u64>) -> Self {
        let code = body.get("code").and_then(Value::as_str).unwrap_or_default();
        let message = body
            .get("error")
            .and_then(Value::as_str)
            .filter(|m| !m.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| tr(i18n::current(), "console.http_status", &[("status", &status.to_string())]));
        match (status, code) {
            // Une Station d'avant : route inconnue sur le réseau (404 sans
            // code, 405), ou refusée d'office par sa garde du relais.
            (404, "") | (405, _) | (403, "relay_forbidden") => Self::StationTooOld,
            (403, "not_trusted") => Self::NotTrusted { message },
            (403, "no_right") => Self::NoRight { message },
            (403, "network_only" | "admin_only") => Self::Elsewhere { message },
            (409, "lent") => Self::Lent { message },
            (409, "session") => Self::InSession { device: body.get("device").and_then(Value::as_str).map(str::to_owned), message },
            (409, "confirm") => Self::Confirm { message },
            (400 | 404 | 409, _) => Self::Invalid { message },
            (429, _) => Self::TooSoon { seconds: body.get("retry_after").and_then(Value::as_u64).or(retry_after), message },
            _ => Self::Other(crate::console::http_error(status, Some(body))),
        }
    }
}

/// Un refus dit par le cœur lui-même.
fn invalid(key: &str) -> SettingsError {
    SettingsError::Invalid { message: tr(i18n::current(), key, &[]) }
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text(i18n::current()))
    }
}

impl std::error::Error for SettingsError {}

/// Un changement attend la Station au plus ce temps (couper un partage,
/// chercher une version, relire les apps).
const CHANGE_WITHIN: Duration = Duration::from_secs(20);
const READ_WITHIN: Duration = Duration::from_secs(8);

impl Console {
    /// `GET /api/computer` : tous les réglages que cette Station ouvre. Une
    /// rubrique absente de la réponse n'existe pas sur cette Station.
    pub fn computer(&self) -> Result<Value, SettingsError> {
        self.computer_call("GET", "", None)
    }

    /// « Rester éveillé pendant une session » ; vaut tout de suite.
    pub fn set_stay_awake(&self, on: bool) -> Result<Power, SettingsError> {
        self.computer_call("PUT", "awake", Some(&json!({ "session": on }))).map(|v| Power::read(&v))
    }

    /// « Sessions inactives » : 0 (jamais), 15, 30 ou 60 minutes ; vaut tout de
    /// suite, session en cours comprise. Une autre durée est refusée.
    pub fn set_idle_minutes(&self, minutes: u32) -> Result<Power, SettingsError> {
        self.computer_call("PUT", "idle", Some(&json!({ "minutes": minutes }))).map(|v| Power::read(&v))
    }

    /// « Démarrer la Station avec l'ordinateur ». Couper : seulement une fois
    /// [`startup_off_warning`] montré et accepté (`confirmed`), sinon la Station
    /// refuse ([`SettingsError::Confirm`]).
    pub fn set_start_with_computer(&self, on: bool, confirmed: bool) -> Result<Power, SettingsError> {
        self.computer_call("PUT", "startup", Some(&json!({ "with_computer": on, "confirm": confirmed }))).map(|v| Power::read(&v))
    }

    /// « Peut réveiller vos autres ordinateurs », sur l'ordinateur allumé.
    pub fn set_wakes_others(&self, on: bool) -> Result<Option<Waking>, SettingsError> {
        self.computer_call("PUT", "wake/others", Some(&json!({ "enabled": on }))).map(|v| Waking::read(&v))
    }

    /// « Réveillé par… », sur l'ordinateur qui dormira, tant qu'il est allumé :
    /// un de [`Waking::computers`], ou `None`, Auto.
    pub fn set_woken_by(&self, computer: Option<&str>) -> Result<Option<Waking>, SettingsError> {
        self.computer_call("PUT", "wake/by", Some(&json!({ "computer": computer }))).map(|v| Waking::read(&v))
    }

    /// Le même, choisi pendant qu'il dormait : refusé ([`SettingsError::Invalid`])
    /// si quelqu'un en a changé depuis.
    pub(crate) fn set_woken_by_since(&self, computer: Option<&str>, changes: u64) -> Result<(), SettingsError> {
        self.computer_call("PUT", "wake/by", Some(&json!({ "computer": computer, "changes": changes }))).map(|_| ())
    }

    /// « {n} peut être réveillé d'ici ».
    pub fn set_wakes(&self, computer: &str, allowed: bool) -> Result<Option<Waking>, SettingsError> {
        self.wake_computer("PUT", computer, Some(&json!({ "allowed": allowed })))
    }

    /// Cet ordinateur et `computer` ne se réveillent plus. Un appareil de
    /// confiance des deux les présentera de nouveau : pour l'empêcher,
    /// [`Self::set_wakes`].
    pub fn forget_wake_computer(&self, computer: &str) -> Result<Option<Waking>, SettingsError> {
        self.wake_computer("DELETE", computer, None)
    }

    /// Présente un autre de ses ordinateurs à celui-ci (`wake::others`).
    pub(crate) fn introduce_computer(&self, computer: &str, name: &str) -> Result<Option<Waking>, SettingsError> {
        self.wake_computer("PUT", computer, Some(&json!({ "name": name })))
    }

    fn wake_computer(&self, method: &str, computer: &str, body: Option<&Value>) -> Result<Option<Waking>, SettingsError> {
        let path = format!("wake/computers/{}", crate::console::path_segment(computer));
        self.computer_call(method, &path, body).map(|v| Waking::read(&v))
    }

    /// « Durée proposée » d'un nouveau prêt ; `None` : « Jusqu'à ce que je
    /// reprenne ». Rend la rubrique `lend`.
    pub fn set_proposed_duration(&self, seconds: Option<u64>) -> Result<Value, SettingsError> {
        self.computer_call("PUT", "lend", Some(&json!({ "duration": seconds })))
    }

    /// Une route des réglages (docs/droits.md, « Routes ») : `path` après
    /// `/api/computer/` (`screen`, `lend/friends/ab12`), chaque segment déjà
    /// écrit par [`crate::console::path_segment`] s'il vient d'ailleurs.
    pub fn computer_call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, SettingsError> {
        let route = if path.is_empty() { "api/computer".to_string() } else { format!("api/computer/{path}") };
        let within = if method == "GET" { READ_WITHIN } else { CHANGE_WITHIN };
        let call = || {
            let request = self.request(method, &route, within);
            let sent = match body {
                Some(b) => request.send_json(b),
                None => request.call(),
            };
            match sent {
                // `refused` note un jeton d'accès échu : l'appel est refait une fois.
                Err(ureq::Error::Status(401, _)) => Err(SettingsError::Other(self.failure(sent.unwrap_err()))),
                sent => match self.answer(sent).map_err(SettingsError::Other)? {
                    // Une Station 0.4.9 ou plus ancienne rend la page d'Admin (200, HTML).
                    Answer::Ok(resp) => resp.into_json::<Value>().map_err(|_| SettingsError::StationTooOld),
                    Answer::Refused(r) => Err(SettingsError::from_reply(r.status, r.body, r.retry_after)),
                },
            }
        };
        self.retry_on_refused_token(call)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(v: Value) -> Info {
        serde_json::from_value(v).unwrap()
    }

    /// App neuve, Station d'avant les rôles : aucun réglage, et ce qu'elle
    /// permettait déjà.
    #[test]
    fn station_d_avant_les_roles() {
        let old = info(json!({ "station": { "version": "0.13.5" }, "lend": { "available": true, "enabled": true }, "account": { "own_device": true } }));
        assert_eq!(old.settings_access(), SettingsAccess::StationTooOld);
        assert!(old.can_restart() && old.can_update() && old.can_lend());
        // Plus ancienne encore : elle ne connaît ni l'un ni l'autre.
        let older = info(json!({}));
        assert!(!older.can_restart() && !older.can_update() && !older.can_lend());
        // `null` : la Station n'a pas pu le dire, rien ne s'ouvre.
        assert_eq!(info(json!({ "access": null })).settings_access(), SettingsAccess::StationTooOld);
        assert!(!SettingsAccess::StationTooOld.text(Lang::Fr).is_empty());
        assert_ne!(SettingsAccess::StationTooOld.text(Lang::Fr), SettingsAccess::StationTooOld.text(Lang::En));
    }

    #[test]
    fn ce_qui_manque_vaut_non() {
        // Station plus récente : rôle et champs inconnus.
        let a = info(json!({ "station": {}, "access": { "role": "gardien", "pouvoirs": ["tout"] } }));
        assert_eq!(a.access.as_ref().unwrap().role, Role::Added);
        assert_eq!(a.settings_access(), SettingsAccess::NotTrusted);
        assert!(!a.can_restart() && !a.can_update());
        let a = info(json!({ "access": { "role": "trusted" } }));
        assert_eq!(a.settings_access(), SettingsAccess::NotTrusted, "le rôle seul n'ouvre rien : la Station dit quoi");
    }

    #[test]
    fn selon_le_role_et_le_moment() {
        let at = |access: Value| info(json!({ "station": {}, "access": access })).settings_access();
        assert_eq!(at(json!({ "role": "trusted", "settings": true, "locked": null })), SettingsAccess::Open);
        assert_eq!(at(json!({ "role": "trusted", "settings": true, "locked": "lent" })), SettingsAccess::Lent);
        assert_eq!(at(json!({ "role": "invited", "settings": false, "until": 1 })), SettingsAccess::Invited);
        let legacy = info(json!({ "station": {}, "access": { "role": "legacy", "settings": false, "restart": true, "update": true, "lend": true } }));
        assert_eq!((legacy.settings_access(), legacy.can_restart()), (SettingsAccess::NotTrusted, true));
        // Les raisons, dans les deux langues.
        for a in [SettingsAccess::Lent, SettingsAccess::NotTrusted, SettingsAccess::Invited] {
            for lang in [Lang::Fr, Lang::En] {
                let text = a.text(lang);
                assert!(!text.is_empty() && !text.starts_with("computer."), "{text}");
            }
        }
    }

    #[test]
    fn veille_demarrage_et_duree_proposee() {
        let v = json!({ "awake": { "session": true }, "startup": { "with_computer": false }, "idle": { "minutes": 30 }, "lend": { "duration": null } });
        assert_eq!(Power::read(&v), Power { stay_awake: Some(true), start_with_computer: Some(false), idle_minutes: Some(30) });
        assert_eq!(proposed_duration(&v), Some(ProposedDuration(None)));
        // Une Station qui ne les a pas, ou ne sait pas lire le démarrage : rien à montrer.
        let old = json!({ "startup": null, "lend": { "enabled": true } });
        assert_eq!((Power::read(&old), proposed_duration(&old)), (Power::default(), None));
        assert_ne!(startup_off_warning(Lang::Fr), startup_off_warning(Lang::En));
        // La vue du prêt : sans la dire, 2 heures ; `null`, sans limite.
        let view = |v: Value| serde_json::from_value::<crate::lend::LendView>(v).unwrap().proposed_duration.0;
        assert_eq!((view(json!({})), view(json!({ "proposed_duration": null })), view(json!({ "proposed_duration": 3600 }))), (Some(7200), None, Some(3600)));
    }

    #[test]
    fn reveil_entre_ordinateurs() {
        let v = json!({ "waking": { "id": "ab", "others": true, "by": null, "plus_tard": 1,
            "computers": [{ "id": "cd", "name": "PC du grenier", "allowed": true, "from_here": true, "wakes_this": false, "code": "off" }],
            "forgotten": [{ "id": "ef", "name": "Vieux PC" }],
            "last": { "id": "cd", "name": "PC du grenier", "by": "iPad", "at": 5, "back_after": 40 } } });
        let w = Waking::read(&v).unwrap();
        assert_eq!(w.forgotten[0].name, "Vieux PC");
        assert!(w.others && w.by.is_none() && w.computers[0].from_here && !w.computers[0].wakes_this);
        assert_eq!(w.last.unwrap().back_after, Some(40));
        // Une Station d'avant, ou sans certificat : rien à montrer.
        for v in [json!({}), json!({ "waking": null }), json!({ "waking": {} })] {
            assert_eq!(Waking::read(&v), None);
        }
    }

    #[test]
    fn refus_de_la_station() {
        let kind = |status, code: &str| SettingsError::from_reply(status, json!({ "error": "texte de la Station", "code": code }), None).kind();
        for (status, code, expected) in [
            (403, "not_trusted", "not_trusted"),
            (403, "no_right", "no_right"),
            (403, "network_only", "elsewhere"),
            (403, "admin_only", "elsewhere"),
            (403, "relay_forbidden", "station_too_old"),
            (409, "lent", "lent"),
            (409, "session", "in_session"),
            (409, "confirm", "confirm"),
            (409, "fixed", "invalid"),
            (400, "bad_request", "invalid"),
            (404, "unknown_device", "invalid"),
            (429, "locked", "too_soon"),
            (401, "unauthorized", "other"),
            (403, "remote_access_off", "other"),
            (500, "failed", "other"),
        ] {
            assert_eq!(kind(status, code), expected, "{status} {code}");
        }
        // Une Station d'avant ne connaît pas la route : son 404 n'a pas de code.
        assert_eq!(SettingsError::from_reply(404, json!({ "error": "route inconnue" }), None).kind(), "station_too_old");
        assert_eq!(SettingsError::from_reply(404, Value::Null, None).kind(), "station_too_old");
        let e = SettingsError::from_reply(409, json!({ "error": "Max", "code": "session", "device": "Mac" }), None);
        assert!(matches!(e, SettingsError::InSession { device: Some(d), .. } if d == "Mac"));
        assert!(SettingsError::StationTooOld.is_access() && !SettingsError::Lent { message: String::new() }.is_access());
    }
}
