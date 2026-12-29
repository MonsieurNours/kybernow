//! « Manette vue par les jeux » : Auto, DualSense ou Xbox (docs/dualsense.md).
//!
//! Le choix se fait en annonçant à l'ordinateur la manette que la personne
//! veut y voir (`Plug` et ses identifiants) : il marche donc aussi avec les
//! Stations d'avant, et se change en pleine session, la manette se
//! reconnectant un instant.

use std::sync::{Arc, Mutex, Weak};

use serde::{Deserialize, Serialize};

use super::pad_extras::{PadModel, PadReport, feature};

/// Les identifiants d'une manette (constructeur, modèle).
pub type PadIds = (Option<u16>, Option<u16>);

const SONY: u16 = 0x054c;
/// DualShock 3 et 4 (et son adaptateur), DualSense, DualSense Edge : celles
/// que les Stations créent en PlayStation.
const SONY_PADS: [u16; 6] = [0x0268, 0x05c4, 0x0ba0, 0x09cc, 0x0ce6, 0x0df2];
const DUALSENSE: PadIds = (Some(SONY), Some(0x0ce6));
pub(crate) const XBOX: PadIds = (Some(0x045e), Some(0x028e));

pub fn is_sony_pad((vendor, product): PadIds) -> bool {
    vendor == Some(SONY) && product.is_some_and(|p| SONY_PADS.contains(&p))
}

/// Une DualSense ou une DualSense Edge.
pub fn is_dualsense((vendor, product): PadIds) -> bool {
    vendor == Some(SONY) && matches!(product, Some(0x0ce6) | Some(0x0df2))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PadView {
    /// Une manette PlayStation reste une DualSense si l'ordinateur sait en
    /// créer une, et devient sinon une manette Xbox, comme toutes les autres.
    #[default]
    Auto,
    /// Toute manette se présente comme une DualSense. Un ordinateur qui n'en
    /// crée pas montre une DualShock 4 (Station Windows sans son pilote).
    DualSense,
    /// Toute manette se présente comme une manette Xbox.
    Xbox,
    /// « Fidèle », le réglage d'avant la 0.90 : chaque manette telle qu'elle
    /// est, quel que soit l'ordinateur.
    #[serde(rename = "asis")]
    AsIs,
}

impl PadView {
    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::DualSense => "dualsense",
            Self::Xbox => "xbox",
            Self::AsIs => "asis",
        }
    }

    /// Une clé gardée par une app ; `None` : inconnue.
    pub fn parse(key: &str) -> Option<Self> {
        [Self::Auto, Self::DualSense, Self::Xbox, Self::AsIs].into_iter().find(|v| v.key() == key)
    }

    /// Le réglage d'avant la 0.90, repris une fois. « Xbox 360 » était d'office :
    /// presque personne ne l'avait choisi, il devient « Auto ». « Fidèle » était
    /// un choix : il reste, et une manette PlayStation garde sa forme même sous
    /// Windows sans pilote, où « Auto » en ferait une Xbox.
    pub fn from_former(xbox360: bool) -> Self {
        if xbox360 { Self::Auto } else { Self::AsIs }
    }

    /// Le choix à cocher parmi les trois : « Fidèle » se montre comme
    /// « DualSense », ce qu'il donne à une manette PlayStation, jusqu'à ce que
    /// la personne choisisse.
    pub fn shown(self) -> Self {
        if self == Self::AsIs { Self::DualSense } else { self }
    }

    /// La manette à annoncer. `dualsense` : l'ordinateur sait créer une
    /// DualSense.
    pub fn ids(self, real: PadIds, dualsense: bool) -> PadIds {
        match self {
            Self::AsIs => real,
            Self::DualSense if is_sony_pad(real) => real,
            Self::DualSense => DUALSENSE,
            Self::Auto if dualsense || !is_sony_pad(real) => real,
            Self::Xbox if !is_sony_pad(real) => real,
            Self::Auto | Self::Xbox => XBOX,
        }
    }
}

/// L'ordinateur crée-t-il une DualSense ? Dit par la Station
/// (`gamepads.dualsense`). Une Station d'avant ne le dit pas : non, quel que
/// soit son système. Celles de Mac et de Linux en créent une, mais sans
/// capteurs ni gâchettes, et sous Linux des jeux y prennent croix pour carré :
/// « Auto » y montre une Xbox, comme avant la 0.90.
pub fn station_has_dualsense(said: Option<bool>) -> bool {
    said == Some(true)
}

/// La ligne « Manette vue par les jeux » d'une session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadChoice {
    pub view: PadView,
    /// L'ordinateur sait créer une DualSense ; `None` : pas encore connu.
    pub dualsense: Option<bool>,
    pub pads: Vec<PadReport>,
}

impl PadChoice {
    /// Pour les apps et les ponts (`view` : `auto`, `dualsense` ou `xbox`, [`PadView::shown`]) : `{view, dualsense, pads: [{id, seen,
    /// features: [{key, works, why}]}]}`. `seen` : `xbox`, `dualshock4`,
    /// `dualsense` ou `null` (une Station d'avant, qui ne le dit pas). Dans
    /// `features`, ce que la manette a, dans l'ordre des écrans ; `why` quand
    /// cela ne marche pas : `xbox` (vue comme une Xbox) ou `computer`
    /// (l'ordinateur ne sait pas).
    pub fn ui_json(&self) -> serde_json::Value {
        const KEYS: [(&str, u32); 5] = [
            ("gyroscope", feature::MOTION),
            ("touchpad", feature::TOUCHPAD),
            ("adaptiveTriggers", feature::TRIGGERS),
            ("lightbar", feature::LIGHTBAR),
            ("hdRumble", feature::HD_HAPTICS),
        ];
        let pads: Vec<serde_json::Value> = self
            .pads
            .iter()
            .map(|p| {
                let features: Vec<serde_json::Value> = KEYS
                    .iter()
                    .filter(|(_, f)| p.has & f != 0)
                    .map(|(key, f)| {
                        let works = p.works & f != 0;
                        let why = (!works).then_some(if p.seen == Some(PadModel::Xbox) { "xbox" } else { "computer" });
                        serde_json::json!({ "key": key, "works": works, "why": why })
                    })
                    .collect();
                let seen = p.seen.map(|m| match m {
                    PadModel::Xbox => "xbox",
                    PadModel::DualShock4 => "dualshock4",
                    PadModel::DualSense => "dualsense",
                });
                serde_json::json!({ "id": p.id, "seen": seen, "features": features })
            })
            .collect();
        serde_json::json!({ "view": self.view.shown().key(), "dualsense": self.dualsense, "pads": pads })
    }
}

#[derive(Default)]
struct Switch {
    /// `None` : l'app n'a que l'ancien réglage (`SessionParams::gamepad_xbox360`).
    chosen: Option<PadView>,
    fallback: PadView,
    station: Option<bool>,
    input: Weak<super::InputPipeline>,
}

/// Le choix d'une session, tenu d'une chaîne d'entrées à la suivante.
#[derive(Default)]
pub(crate) struct PadSwitch(Mutex<Switch>);

impl PadSwitch {
    pub(crate) fn set(&self, view: PadView) {
        self.change(|s| s.chosen = Some(view));
    }

    /// L'ancien réglage : « Xbox 360 » ou « Fidèle ».
    pub(crate) fn set_fallback(&self, xbox360: bool) {
        self.change(|s| s.fallback = if xbox360 { PadView::Xbox } else { PadView::AsIs });
    }

    /// Ce que dit la Station avant la session ([`station_has_dualsense`]).
    pub(crate) fn set_station(&self, dualsense: bool) {
        self.change(|s| s.station = Some(dualsense));
    }

    fn change(&self, f: impl FnOnce(&mut Switch)) {
        let (view, station, input) = {
            let mut s = self.0.lock().unwrap();
            f(&mut s);
            (s.chosen.unwrap_or(s.fallback), s.station, s.input.upgrade())
        };
        if let Some(input) = input {
            input.set_pad_view(view, station);
        }
    }

    pub(crate) fn attach(&self, input: &Arc<super::InputPipeline>) {
        self.change(|s| s.input = Arc::downgrade(input));
    }

    pub(crate) fn choice(&self) -> PadChoice {
        let s = self.0.lock().unwrap();
        let input = s.input.upgrade();
        PadChoice {
            view: s.chosen.unwrap_or(s.fallback),
            dualsense: input.as_ref().and_then(|i| i.host_dualsense()).or(s.station),
            pads: input.map(|i| i.pad_reports()).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DS5: PadIds = (Some(0x054c), Some(0x0ce6));
    const DS4: PadIds = (Some(0x054c), Some(0x09cc));
    const SERIES: PadIds = (Some(0x045e), Some(0x0b13));
    const SWITCH: PadIds = (Some(0x057e), Some(0x2009));

    #[test]
    fn manette_annoncee() {
        // Auto : la DualSense reste elle-même là où l'ordinateur sait la créer.
        assert_eq!(PadView::Auto.ids(DS5, true), DS5);
        assert_eq!(PadView::Auto.ids(DS5, false), XBOX);
        assert_eq!(PadView::Auto.ids(DS4, false), XBOX);
        assert_eq!(PadView::Auto.ids(SERIES, true), SERIES);
        assert_eq!(PadView::Auto.ids((None, None), true), (None, None));
        for pad in [SERIES, SWITCH, (None, None)] {
            assert_eq!(PadView::DualSense.ids(pad, false), DUALSENSE);
            assert_eq!(PadView::Xbox.ids(pad, true), pad, "déjà une Xbox pour l'ordinateur");
        }
        assert_eq!(PadView::DualSense.ids(DS4, true), DS4);
        assert_eq!(PadView::Xbox.ids(DS5, true), XBOX);
        assert_eq!(PadView::AsIs.ids(DS5, false), DS5, "« Fidèle » : comme avant");
    }

    #[test]
    fn cles_et_station() {
        for v in [PadView::Auto, PadView::DualSense, PadView::Xbox, PadView::AsIs] {
            assert_eq!(PadView::parse(v.key()), Some(v));
            assert_eq!(serde_json::to_value(v).unwrap(), v.key());
        }
        assert_eq!(PadView::parse("fidele"), None);
        assert!(station_has_dualsense(Some(true)));
        assert!(!station_has_dualsense(Some(false)));
        // Une Station 0.13.5, Linux et Mac compris : « Auto » y reste une Xbox, « Fidèle » ne change pas.
        let mute = station_has_dualsense(None);
        assert_eq!((PadView::Auto.ids(DS5, mute), PadView::AsIs.ids(DS5, mute)), (XBOX, DS5));
    }

    #[test]
    fn ligne_du_menu() {
        let has = feature::MOTION | feature::TRIGGERS;
        let choice = PadChoice {
            view: PadView::Auto,
            dualsense: Some(false),
            pads: vec![
                PadReport { id: 0, seen: Some(PadModel::DualShock4), has, works: feature::MOTION },
                PadReport { id: 1, seen: Some(PadModel::Xbox), has, works: 0 },
                PadReport { id: 2, seen: None, has: 0, works: 0 },
            ],
        };
        let ui = choice.ui_json();
        assert_eq!(ui["view"], "auto");
        assert_eq!(ui["pads"][0]["seen"], "dualshock4");
        assert_eq!(ui["pads"][0]["features"][0], serde_json::json!({"key": "gyroscope", "works": true, "why": null}));
        assert_eq!(ui["pads"][0]["features"][1], serde_json::json!({"key": "adaptiveTriggers", "works": false, "why": "computer"}));
        assert_eq!(ui["pads"][1]["features"][0]["why"], "xbox");
        assert_eq!(ui["pads"][2], serde_json::json!({"id": 2, "seen": null, "features": []}));
    }

    #[test]
    fn reprise_du_reglage_d_avant() {
        // « Xbox 360 », d'office : la DualSense passe là où l'ordinateur sait.
        assert_eq!(PadView::from_former(true).ids(DS5, true), DS5);
        assert_eq!(PadView::from_former(true).ids(DS5, false), XBOX);
        // « Fidèle » : toujours une PlayStation, et une Xbox reste une Xbox.
        let kept = PadView::from_former(false);
        assert_eq!((kept.ids(DS5, false), kept.ids(SERIES, true)), (DS5, SERIES));
        assert_eq!(PadView::parse(kept.key()), Some(kept), "gardé tel quel d'un lancement à l'autre");
        assert_eq!([kept, PadView::Auto, PadView::Xbox].map(|v| v.shown().key()), ["dualsense", "auto", "xbox"]);
    }

    #[test]
    fn ancien_reglage_puis_choix() {
        let s = PadSwitch::default();
        s.set_fallback(true);
        assert_eq!(s.choice().view, PadView::Xbox);
        s.set_fallback(false);
        assert_eq!(s.choice().view, PadView::AsIs);
        s.set(PadView::Auto);
        s.set_station(true);
        let c = s.choice();
        assert_eq!((c.view, c.dualsense), (PadView::Auto, Some(true)));
    }
}
