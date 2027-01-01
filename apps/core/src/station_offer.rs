//! Mise à jour des Stations proposée par les apps, sans passer par les
//! réglages (docs/link-ui.md, « Mise à jour des Stations ») : le bandeau de
//! l'accueil, la puce « · Mise à jour » des autres ordinateurs, l'avis après
//! une mise à jour de l'app, et quand demander à la Station de vérifier
//! (`Console::station_check`). Le même calcul dans toutes les apps ; les
//! textes sont dans leurs catalogues.
//!
//! Rien n'est gardé ici : l'app garde, par ordinateur, un [`Memory`] (JSON)
//! et, pour toute l'app, la dernière version lancée (voir [`app_updated`]).
//! Les apps qui passent par une interface C ou JNI appellent [`evaluate`]
//! (JSON en entrée et en sortie).

use serde::{Deserialize, Serialize};

use crate::computer::Role;
use crate::console::{Console, StationInfo};
use crate::i18n::{self, Lang, tr};
use crate::update::newer;

/// « Plus tard » : le bandeau revient au bout de 7 jours (ou avec une
/// version plus récente).
pub const SNOOZE_SECS: u64 = 7 * 24 * 3600;
/// Au plus une demande de vérification par jour et par ordinateur.
pub const CHECK_EVERY_SECS: u64 = 24 * 3600;
/// Après un refus par le relais (compte, droit, accès coupé) : pas de nouvelle
/// lecture avant ce temps.
pub const REFUSED_WAIT_SECS: u64 = 2 * 3600;
/// L'avis après une mise à jour de l'app attend au plus ce temps les
/// vérifications des ordinateurs en ligne.
pub use kybernow_rules::limits::STATION_NOTICE_WAIT_SECS as NOTICE_WAIT_SECS;

/// Gardé par l'app pour chaque ordinateur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// « Plus tard » : la version remise à plus tard, et quand (secondes Unix).
    #[serde(default)]
    pub snoozed_version: Option<String>,
    #[serde(default)]
    pub snoozed_at: u64,
    /// Dernière vérification demandée : la version de l'app d'alors, et quand.
    #[serde(default)]
    pub checked_app_version: Option<String>,
    #[serde(default)]
    pub checked_at: u64,
    /// Dernière lecture par le relais ([`look_away`]) : de même.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_app_version: Option<String>,
    #[serde(default)]
    pub away_at: u64,
    /// Refusée : pas avant cet instant ([`REFUSED_WAIT_SECS`]).
    #[serde(default)]
    pub away_not_before: u64,
}

impl Memory {
    /// « Plus tard » sur le bandeau (ou dans l'avis) pour cette version.
    pub fn snooze(&mut self, version: &str, now: u64) {
        self.snoozed_version = Some(version.to_string());
        self.snoozed_at = now;
    }

    /// Une vérification vient d'être demandée à la Station.
    pub fn checked(&mut self, app_version: &str, now: u64) {
        self.checked_app_version = Some(app_version.to_string());
        self.checked_at = now;
    }

    fn snoozed(&self, version: &str, now: u64) -> bool {
        self.snoozed_version.as_deref() == Some(version) && now < self.snoozed_at.saturating_add(SNOOZE_SECS)
    }
}

/// Ce que l'app sait de l'ordinateur à cet instant.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Context {
    /// `station` de `GET /api/stream/info` (absent : Station trop ancienne,
    /// ou pas encore lue).
    #[serde(default)]
    pub station: Option<StationInfo>,
    /// Cet appareil peut mettre la Station à jour : ordinateur appairé, ou
    /// ordinateur d'un compte KyberNow avec le droit `admin`. Jamais un
    /// invité, un prêt, ni « Regarder » seul.
    #[serde(default)]
    pub may_update: bool,
    /// Joignable : sur le réseau, ou par le relais (`away`).
    #[serde(default)]
    pub online: bool,
    /// Joignable seulement par le relais (« Hors de chez vous »).
    #[serde(default)]
    pub away: bool,
    /// Et cet appareil peut la mettre à jour par là : [`Away::can_update`],
    /// gardé avec l'annonce.
    #[serde(default)]
    pub away_update: bool,
    /// Une session de cet appareil est ouverte (avec cet ordinateur ou un autre).
    #[serde(default)]
    pub in_session: bool,
    /// Secondes Unix.
    #[serde(default)]
    pub now: u64,
}

/// Le bandeau de l'accueil, pour l'ordinateur choisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Banner {
    /// Rien à montrer.
    None,
    /// « KyberNow Station {v} est disponible pour cet ordinateur. Environ une
    /// minute. » ; « Mettre à jour », « Plus tard ».
    Update { version: String },
    /// « Mise à jour de la Station… » (lancée ailleurs, ou depuis cet appareil).
    Installing,
    /// La version exige l'installateur, sur l'ordinateur ; « Plus tard » seul.
    Setup { version: String },
    /// Hors de chez vous, et pas depuis cet appareil ; « Plus tard » seul.
    Away { version: String },
}

/// Version disponible que cet appareil peut proposer, sans égard à « Plus tard ».
fn offered(ctx: &Context) -> Option<&StationInfo> {
    let station = ctx.station.as_ref()?;
    let u = &station.update;
    ((ctx.may_update || (ctx.away && ctx.away_update)) && ctx.online && (u.available || u.installing) && !station.restarting).then_some(station)
}

/// Le bandeau de l'ordinateur choisi (jamais en session, jamais hors ligne).
pub fn banner(ctx: &Context, memory: &Memory) -> Banner {
    if ctx.in_session {
        return Banner::None;
    }
    let Some(station) = offered(ctx) else { return Banner::None };
    let u = &station.update;
    if u.installing {
        return Banner::Installing;
    }
    let Some(version) = u.version.clone().filter(|v| !v.is_empty()) else { return Banner::None };
    if memory.snoozed(&version, ctx.now) {
        return Banner::None;
    }
    if u.requires_setup {
        Banner::Setup { version }
    } else if !u.installable {
        // Paquet refusé : la rubrique Station des réglages le dit.
        Banner::None
    } else if ctx.away && !ctx.away_update {
        Banner::Away { version }
    } else {
        Banner::Update { version }
    }
}

/// Ce que dit le bandeau ; vide pour [`Banner::None`]. Hors de chez soi, la mise à
/// jour se propose comme à la maison à qui en a le droit, en disant que
/// l'ordinateur ne répondra plus pendant ce temps : personne n'est devant.
pub fn banner_text(ctx: &Context, banner: &Banner, lang: Lang) -> String {
    let (key, version) = match banner {
        Banner::None => return String::new(),
        Banner::Installing => ("installing", ""),
        Banner::Update { version } if ctx.away => ("update_away", version.as_str()),
        Banner::Update { version } => ("update", version.as_str()),
        Banner::Setup { version } => ("setup", version.as_str()),
        Banner::Away { version } => ("away", version.as_str()),
    };
    tr(lang, &format!("station_offer.{key}"), &[("version", version)])
}

/// La puce « · Mise à jour » d'un ordinateur dans la rangée des autres
/// (« Plus tard » ne l'enlève pas).
pub fn chip(ctx: &Context) -> bool {
    offered(ctx).is_some_and(|s| s.update.available && s.update.version.as_deref().is_some_and(|v| !v.is_empty()))
}

/// L'ordinateur entre dans l'avis après une mise à jour de l'app : une
/// version installable depuis l'app, sur le réseau (pas par le relais), hors
/// session. Rend cette version. « Plus tard » d'avant n'y compte pas : une
/// nouvelle version de l'app est un nouveau moment.
pub fn notice_version(ctx: &Context) -> Option<String> {
    if ctx.in_session || ctx.away {
        return None;
    }
    let s = offered(ctx)?;
    let u = &s.update;
    (u.available && u.installable && !u.requires_setup && !u.installing)
        .then(|| u.version.clone())
        .flatten()
        .filter(|v| !v.is_empty())
}

/// Demander à la Station de vérifier ses mises à jour maintenant
/// (`Console::station_check`) : la version de l'app a changé depuis la
/// dernière demande à cet ordinateur, ou la Station est plus ancienne que
/// l'app ; au plus une fois par jour, jamais en session, et seulement quand
/// elle n'annonce pas déjà une version.
pub fn should_check(ctx: &Context, memory: &Memory, app_version: &str) -> bool {
    if ctx.in_session || !ctx.may_update || !ctx.online {
        return false;
    }
    let Some(station) = ctx.station.as_ref() else { return false };
    if station.update.available || station.update.installing || station.restarting {
        return false;
    }
    let app_changed = memory.checked_app_version.as_deref() != Some(app_version);
    let behind = !station.version.is_empty() && newer(app_version, &station.version);
    let due = app_changed || ctx.now >= memory.checked_at.saturating_add(CHECK_EVERY_SECS);
    (app_changed || behind) && due
}

/// Ce que [`look_away`] a trouvé.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Away {
    /// L'annonce de la Station, à montrer (« Hors de chez vous », puis au
    /// retour) ; `None` : pas joint, pas pour cet appareil, ou pas le moment.
    pub station: Option<StationInfo>,
    /// Cet appareil peut la mettre à jour **d'ici** (compte KyberNow avec le
    /// droit Administrer) ; sinon, une fois rentré.
    pub can_update: bool,
    /// À garder à la place de l'ancienne.
    pub memory: Memory,
    /// Une coupure : rien de lu, rien de refusé, `memory` inchangée. À l'app d'attendre un peu avant de redemander.
    #[serde(skip)]
    pub missed: bool,
}

/// Lire l'annonce d'une Station « Hors de chez vous » : une fois par jour et
/// par ordinateur, ou quand la version de l'app a changé.
pub fn away_due(memory: &Memory, app_version: &str, now: u64) -> bool {
    // Un refus ne se redemande pas à chaque passage : la Station compte les
    // refus d'une même adresse, et toute la maison en souffrirait. (Horloge
    // reculée depuis : l'attente ne s'allonge pas.)
    if now < memory.away_not_before && memory.away_not_before - now <= REFUSED_WAIT_SECS {
        return false;
    }
    memory.away_app_version.as_deref() != Some(app_version) || now >= memory.away_at.saturating_add(CHECK_EVERY_SECS)
}

/// Les mises à jour de la Station, loin de chez soi. L'app ne demande au relais
/// que la présence de ses ordinateurs : elle ne sait donc rien de leur version.
/// Ici, `console` (par le relais) lit `info` quand c'est le moment
/// ([`away_due`]), et demande à la Station de vérifier si cet appareil en a le
/// droit **par ce chemin** (`access.update`). Sinon l'annonce suffit : la Station
/// vérifie d'elle-même toutes les six heures. Le droit est celui du réseau
/// local, jamais plus. Hors session, hors du fil de l'interface (une demi-minute
/// au plus).
pub fn look_away(console: &Console, memory: &Memory, app_version: &str, now: u64) -> Away {
    let mut out = Away { memory: memory.clone(), ..Away::default() };
    if !away_due(memory, app_version, now) {
        return out;
    }
    let info = match console.info() {
        Ok(info) => info,
        Err(e) => {
            log::info!("mise à jour de la Station : {} pas lu par le relais ({e})", console.host());
            // Pas joint : au prochain passage. Le reste est un refus.
            out.missed = e.is_cut();
            if !out.missed {
                out.memory.away_not_before = now + REFUSED_WAIT_SECS;
            }
            return out;
        }
    };
    out.memory.away_app_version = Some(app_version.to_string());
    out.memory.away_at = now;
    out.memory.away_not_before = 0;
    // Chez lui, cet appareil pourrait-il la mettre à jour ? Ajouté sans
    // confiance, ou par une invitation : rien à lui dire.
    let at_home = info.access.as_ref().is_none_or(|a| a.update || matches!(a.role, Role::Trusted | Role::Legacy));
    let Some(station) = info.station.clone().filter(|_| at_home) else { return out };
    // Une Station d'avant les rôles ne dit pas ce qu'elle laisse faire par ici.
    out.can_update = info.access.as_ref().is_some_and(|a| a.update);
    let ctx = Context { station: Some(station.clone()), may_update: out.can_update, online: true, away: true, away_update: out.can_update, in_session: false, now };
    let checked = should_check(&ctx, memory, app_version).then(|| console.station_check());
    out.station = Some(match checked {
        Some(Ok(answer)) => {
            out.memory.checked(app_version, now);
            answer.unwrap_or(station)
        }
        Some(Err(e)) => {
            log::info!("mise à jour de la Station : vérification refusée par le relais ({e})");
            station
        }
        None => station,
    });
    out
}

/// [`look_away`] pour un pont : `memory` en JSON (illisible : vide), la réponse
/// aussi (`station`, `can_update`, `memory`).
pub fn look_away_json(console: &Console, memory: &str, app_version: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let memory: Memory = serde_json::from_str(memory).unwrap_or_default();
    serde_json::to_string(&look_away(console, &memory, app_version, now)).unwrap_or_default()
}

/// Dernière version lancée à passer à [`app_updated`] quand l'app n'en a
/// pas encore gardé mais connaît déjà au moins un ordinateur : elle vient
/// d'une version d'avant cet avis (0.11.2 ou plus ancienne), c'est donc une
/// mise à jour et pas un premier lancement.
pub use kybernow_rules::limits::STATION_NOTICE_BEFORE as BEFORE_NOTICE;
pub use kybernow_rules::looks::FarLooks;

/// Premier lancement après une mise à jour de l'app (pas le tout premier
/// lancement : `last_launched` vide) : l'avis peut s'afficher.
pub fn app_updated(last_launched: Option<&str>, current: &str) -> bool {
    last_launched.is_some_and(|last| !last.is_empty() && newer(current, last))
}

/// Entrée de [`evaluate`].
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Input {
    #[serde(flatten)]
    pub context: Context,
    #[serde(default)]
    pub memory: Memory,
    /// Version de l'app.
    #[serde(default)]
    pub app_version: String,
}

/// Sortie de [`evaluate`].
#[derive(Debug, Clone, Serialize)]
pub struct Output {
    pub banner: Banner,
    /// [`banner_text`], dans la langue de l'app.
    pub text: String,
    pub chip: bool,
    pub notice_version: Option<String>,
    pub should_check: bool,
}

/// Tout le calcul pour un ordinateur, en une fois (interfaces C et JNI).
pub fn evaluate(input: &Input) -> Output {
    let banner = banner(&input.context, &input.memory);
    Output {
        text: banner_text(&input.context, &banner, i18n::current()),
        banner,
        chip: chip(&input.context),
        notice_version: notice_version(&input.context),
        should_check: should_check(&input.context, &input.memory, &input.app_version),
    }
}

/// [`evaluate`] en JSON ; une entrée illisible donne « rien à montrer ».
pub fn evaluate_json(input: &str) -> String {
    let input: Input = serde_json::from_str(input).unwrap_or_default();
    serde_json::to_string(&evaluate(&input)).unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::console::StationUpdate;

    const NOW: u64 = 1_800_000_000;

    fn ctx(version: &str, update: StationUpdate) -> Context {
        Context {
            station: Some(StationInfo { version: version.into(), update, restarting: false }),
            may_update: true,
            online: true,
            away: false,
            away_update: false,
            in_session: false,
            now: NOW,
        }
    }

    fn available(v: &str) -> StationUpdate {
        StationUpdate { available: true, version: Some(v.into()), installable: true, requires_setup: false, installing: false }
    }

    #[test]
    fn banner_offers_an_installable_version() {
        let c = ctx("0.11.2", available("0.11.3"));
        assert_eq!(banner(&c, &Memory::default()), Banner::Update { version: "0.11.3".into() });
        assert!(chip(&c));
        assert_eq!(notice_version(&c).as_deref(), Some("0.11.3"));
    }

    #[test]
    fn nothing_for_whoever_may_not_update_or_offline_or_in_session() {
        let mut c = ctx("0.11.2", available("0.11.3"));
        c.may_update = false;
        assert_eq!(banner(&c, &Memory::default()), Banner::None);
        assert!(!chip(&c));
        let mut c = ctx("0.11.2", available("0.11.3"));
        c.online = false;
        assert_eq!(banner(&c, &Memory::default()), Banner::None);
        let mut c = ctx("0.11.2", available("0.11.3"));
        c.in_session = true;
        assert_eq!(banner(&c, &Memory::default()), Banner::None);
        assert_eq!(notice_version(&c), None);
        assert!(!should_check(&c, &Memory::default(), "0.11.3"));
    }

    #[test]
    fn later_hides_for_seven_days_or_until_a_newer_version() {
        let c = ctx("0.11.2", available("0.11.3"));
        let mut m = Memory::default();
        m.snooze("0.11.3", NOW - 3600);
        assert_eq!(banner(&c, &m), Banner::None);
        assert!(chip(&c), "la puce reste");
        m.snooze("0.11.3", NOW - SNOOZE_SECS);
        assert_eq!(banner(&c, &m), Banner::Update { version: "0.11.3".into() });
        m.snooze("0.11.3", NOW - 3600);
        let newer = ctx("0.11.2", available("0.11.4"));
        assert_eq!(banner(&newer, &m), Banner::Update { version: "0.11.4".into() });
        // L'avis après une mise à jour de l'app ne tient pas compte de « Plus tard ».
        assert_eq!(notice_version(&c).as_deref(), Some("0.11.3"));
    }

    #[test]
    fn setup_away_installing_and_refused() {
        let mut u = available("0.12.0");
        u.requires_setup = true;
        u.installable = false;
        let c = ctx("0.11.2", u);
        assert_eq!(banner(&c, &Memory::default()), Banner::Setup { version: "0.12.0".into() });
        assert_eq!(notice_version(&c), None);

        let mut c = ctx("0.11.2", available("0.11.3"));
        c.away = true;
        assert_eq!(banner(&c, &Memory::default()), Banner::Away { version: "0.11.3".into() });
        assert_eq!(notice_version(&c), None);

        // Un appareil qui le peut d'ici la propose comme à la maison, et prévient.
        c.away_update = true;
        let b = banner(&c, &Memory::default());
        assert_eq!(b, Banner::Update { version: "0.11.3".into() });
        for (lang, home, warned) in [(Lang::Fr, "une minute", "injoignable quelques minutes"), (Lang::En, "a minute", "unreachable for a few minutes")] {
            assert!(banner_text(&c, &b, lang).contains(warned));
            let at_home = Context { away: false, ..c.clone() };
            assert!(banner_text(&at_home, &b, lang).contains(home) && !banner_text(&at_home, &b, lang).contains(warned));
            for b in [Banner::Installing, Banner::Setup { version: "1".into() }, Banner::Away { version: "1".into() }] {
                assert!(!banner_text(&c, &b, lang).starts_with("station_offer."), "{b:?}");
            }
        }
        assert!(banner_text(&c, &Banner::Away { version: "0.11.3".into() }, Lang::Fr).contains("appareil de confiance"));

        let mut u = available("0.11.3");
        u.installing = true;
        assert_eq!(banner(&ctx("0.11.2", u), &Memory::default()), Banner::Installing);

        let mut u = available("0.11.3");
        u.installable = false;
        assert_eq!(banner(&ctx("0.11.2", u), &Memory::default()), Banner::None);
    }

    /// Loin de chez soi : une lecture par jour ; la vérification à qui en a le
    /// droit par ce chemin ; l'annonce seule à qui l'aura une fois rentré ; rien
    /// aux autres.
    #[test]
    fn loin_de_chez_soi_selon_le_role() {
        use crate::console::tests::fake_admin_pinned;
        const CHECKED: &str = r#"{"ok":true,"station":{"version":"0.90.0","update":{"available":true,"version":"0.90.1","installable":true}}}"#;
        let look = |access: &'static str, m: &Memory| {
            let info = format!(r#"{{"hostname":"PC","station":{{"version":"0.90.0","update":{{}}}}{access}}}"#);
            let (port, seen, fp) = fake_admin_pinned(vec![(200, "", Box::leak(info.into_boxed_str())), (200, "", CHECKED)]);
            let away = look_away(&Console::new("127.0.0.1", port, "mac", "x", Some(fp)), m, "0.90.1", NOW);
            let lines: Vec<String> = seen.lock().unwrap().iter().map(|(l, _)| l.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect();
            (away, lines)
        };
        let m = Memory::default();
        // Un compte qui administre : elle vérifie, et l'app peut mettre à jour d'ici.
        let (a, lines) = look(r#","access":{"role":"trusted","update":true}"#, &m);
        assert_eq!(lines, ["GET /api/stream/info", "POST /api/stream/station/check"]);
        assert_eq!((a.station.unwrap().update.version.as_deref(), a.can_update), (Some("0.90.1"), true));
        // Une fois par jour.
        let (again, lines) = look(r#","access":{"role":"trusted","update":true}"#, &a.memory);
        assert!(lines.is_empty() && again.station.is_none() && again.memory == a.memory);
        assert!(away_due(&a.memory, "0.90.1", NOW + CHECK_EVERY_SECS) && away_due(&a.memory, "0.90.2", NOW + 1));
        // De confiance, mais pas par le relais ; ou une Station 0.13.5, qui ne dit pas les rôles.
        for access in [r#","access":{"role":"trusted","update":false}"#, r#","access":{"role":"legacy"}"#, ""] {
            let (a, lines) = look(access, &m);
            assert_eq!((lines.len(), a.can_update, a.station.unwrap().version.as_str()), (1, false, "0.90.0"), "{access}");
        }
        for access in [r#","access":{"role":"added"}"#, r#","access":{"role":"invited"}"#] {
            let (a, lines) = look(access, &m);
            assert_eq!((lines.len(), a.station), (1, None), "{access}");
        }
        // Refusé : noté, et plus rien pendant au moins une heure, même si l'app change de version.
        let (port, seen, fp) = fake_admin_pinned(vec![(401, "", r#"{"error":"non"}"#); 4]);
        let console = Console::new("127.0.0.1", port, "mac", "x", Some(fp));
        let mut kept = look_away(&console, &m, "0.90.1", NOW).memory;
        let once = seen.lock().unwrap().len();
        for later in [1, 60, 3600] {
            kept = look_away(&console, &kept, "0.90.2", NOW + later).memory;
        }
        assert_eq!((once, seen.lock().unwrap().len()), (1, 1));
        assert!(away_due(&kept, "0.90.1", NOW + REFUSED_WAIT_SECS) && away_due(&kept, "0.90.1", NOW - 30 * 24 * 3600));
        // Un compte sans réseau, son jeton échu : rien n'est refusé, nouvel essai la prochaine fois.
        let (port, seen, fp) = fake_admin_pinned(vec![(200, "", CHECKED)]);
        let off = look_away(&crate::console::tests::account_console(port, &fp, vec![]), &m, "0.90.1", NOW);
        let cut = Away { missed: true, ..Away::default() };
        assert_eq!((&off, seen.lock().unwrap().len()), (&cut, 0));
        // Pas joint : nouvel essai la prochaine fois.
        let off = look_away(&Console::new("127.0.0.1", 1, "mac", "x", None), &m, "0.90.1", NOW);
        assert_eq!(off, cut);
        let v: serde_json::Value = serde_json::from_str(&look_away_json(&Console::new("127.0.0.1", 1, "mac", "x", None), "illisible", "0.90.1")).unwrap();
        assert!(v["station"].is_null() && v["memory"]["away_at"] == 0);
    }

    #[test]
    fn check_after_an_app_update_or_when_the_station_is_behind() {
        let up_to_date = StationUpdate::default();
        let mut m = Memory::default();
        // Jamais demandé : la version de l'app « a changé ».
        assert!(should_check(&ctx("0.11.3", up_to_date.clone()), &m, "0.11.3"));
        m.checked("0.11.3", NOW - 60);
        // Même version de l'app, Station au même niveau : pas de demande.
        assert!(!should_check(&ctx("0.11.3", up_to_date.clone()), &m, "0.11.3"));
        // Station plus ancienne : une fois par jour.
        assert!(!should_check(&ctx("0.11.2", up_to_date.clone()), &m, "0.11.3"));
        m.checked_at = NOW - CHECK_EVERY_SECS;
        assert!(should_check(&ctx("0.11.2", up_to_date.clone()), &m, "0.11.3"));
        // L'app passe en 0.11.4 : tout de suite.
        m.checked("0.11.3", NOW - 60);
        assert!(should_check(&ctx("0.11.3", up_to_date), &m, "0.11.4"));
        // Une version déjà annoncée : rien à demander.
        assert!(!should_check(&ctx("0.11.2", available("0.11.3")), &Memory::default(), "0.11.4"));
    }

    #[test]
    fn app_updated_not_on_first_launch() {
        assert!(!app_updated(None, "0.11.3"));
        assert!(!app_updated(Some(""), "0.11.3"));
        assert!(!app_updated(Some("0.11.3"), "0.11.3"));
        assert!(app_updated(Some("0.11.2"), "0.11.3"));
    }

    #[test]
    fn evaluate_json_round_trip() {
        let out = evaluate_json(
            r#"{"station":{"version":"0.11.2","update":{"available":true,"version":"0.11.3","installable":true}},
                "may_update":true,"online":true,"now":1800000000,"memory":{},"app_version":"0.11.3"}"#,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["banner"]["kind"], "update");
        assert_eq!(v["banner"]["version"], "0.11.3");
        assert_eq!(v["chip"], true);
        assert_eq!(v["notice_version"], "0.11.3");
        assert_eq!(v["should_check"], false);
        assert_eq!(serde_json::from_str::<serde_json::Value>(&evaluate_json("nope")).unwrap()["banner"]["kind"], "none");
    }
}
