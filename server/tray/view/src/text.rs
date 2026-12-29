//! Textes : ceux des maquettes, dans le catalogue commun des écrans
//! (`apps/core/src/i18n/ecrans/system`), et sous `station.` ceux que les
//! maquettes ne montrent pas (`i18n/`). Règles : docs/i18n.md.

use std::sync::OnceLock;

use serde_json::{Value, json};

#[path = "../../../admin/src/i18n/common.rs"]
pub mod common;
pub use common::{Lang, session_lang};

const SCREENS: [&str; 2] = [
    include_str!("../../../../apps/core/src/i18n/ecrans/system.fr.json"),
    include_str!("../../../../apps/core/src/i18n/ecrans/system.en.json"),
];
const STATION: [&str; 2] = [include_str!("../i18n/fr.json"), include_str!("../i18n/en.json")];

/// Les parties du catalogue que l'icône de la Station montre ; le reste est à Link.
const PARTS: [&str; 12] = [
    "status", "stationMenu", "request", "page", "share", "lend", "browser", "stationPage", "confirm", "notification", "systemMenu", "stationNotice",
];

fn catalog(lang: Lang) -> &'static Value {
    static CATALOGS: OnceLock<[Value; 2]> = OnceLock::new();
    let all = CATALOGS.get_or_init(|| {
        [0, 1].map(|i| {
            let screens: Value = serde_json::from_str(SCREENS[i]).expect("system.json");
            let mut out = json!({ "station": serde_json::from_str::<Value>(STATION[i]).expect("station.json") });
            for part in PARTS {
                out[part] = screens[part].clone();
            }
            out["stationMenu"]["stopRecordingSince"] = screens["linkMenu"]["stopRecording"].clone();
            out["confirm"]["cancel"] = screens["linuxDownload"]["cancel"].clone();
            out
        })
    });
    &all[usize::from(lang == Lang::En)]
}

/// Texte de `key` (« partie.cle »), `{nom}` remplacé par sa valeur.
pub fn tr(lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
    let text = common::lookup(catalog(lang), key).or_else(|| common::lookup(catalog(Lang::Fr), key)).unwrap_or(key);
    common::fill(text, |name| args.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_string()))
}

/// Une forme par nombre : `key.one`, `key.other` (`{n}` y est le nombre).
pub fn trn(lang: Lang, key: &str, n: usize) -> String {
    tr(lang, &format!("{key}.{}", if lang.singular(n as u64) { "one" } else { "other" }), &[("n", &n.to_string())])
}

/// Les textes que la page du panneau prend telle quelle.
pub fn panel_texts(lang: Lang) -> Value {
    let all = catalog(lang);
    json!({
        "back": all["page"]["back"],
        "copied": all["station"]["copied"],
        "share": all["share"],
        "lend": all["lend"],
        "browser": all["browser"],
        "cancel": all["confirm"]["cancel"],
        "preparingLink": all["station"]["preparingLink"],
        "loadingScreens": all["station"]["loadingScreens"],
    })
}

#[cfg(test)]
pub(crate) fn check() {
    common::check_catalogs(catalog(Lang::Fr), catalog(Lang::En)).unwrap();
}

#[cfg(test)]
pub(crate) fn exists(key: &str) -> bool {
    common::lookup(catalog(Lang::Fr), key).is_some()
}
