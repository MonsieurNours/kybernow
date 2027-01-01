//! « Manette vue par les jeux : Auto, DualSense, Xbox » (docs/dualsense.md) : ce que l'app garde, et ce que le cœur dit de
//! chaque manette (`Session::pad_choice().ui_json()`). L'interface se compile sans le cœur : la règle est la sienne.

use crate::i18n::tr;
use crate::textes::tx;
use serde_json::Value;

pub const AUTO: &str = "auto";
/// Les choix de l'écran, dans l'ordre ; « asis » est l'ancien « Fidèle », gardé tel quel.
const KEYS: [&str; 4] = [AUTO, "dualsense", "xbox", "asis"];

/// Le choix gardé ; sans lui, le réglage d'avant la 0.90 : « Xbox 360 », d'office, devient « Auto », « Fidèle » reste.
pub fn key(kept: &str, xbox360: bool) -> &'static str {
    KEYS.into_iter().find(|k| *k == kept).unwrap_or(if xbox360 { AUTO } else { "asis" })
}
/// Le rang à cocher : « Fidèle » se montre comme « DualSense », tant que l'on n'a pas choisi.
pub fn at(key: &str) -> usize {
    match key { AUTO => 0, "xbox" => 2, _ => 1 }
}
pub fn of(i: usize) -> &'static str {
    KEYS[i.min(2)]
}
/// Ce que les apps d'avant lisent encore.
pub fn former(key: &str) -> bool {
    matches!(key, AUTO | "xbox")
}

/// Ce qui marche, ou non, avec la manette `id` : le nom, et la raison d'un « non ». Vide : rien n'est su, rien n'est promis.
pub fn features(report: &Value, id: u32) -> Vec<(String, bool, String)> {
    let Some(p) = report["pads"].as_array().and_then(|l| l.iter().find(|p| p["id"] == id)) else { return Vec::new() };
    if p["seen"].is_null() { return Vec::new() }
    let mut l: Vec<(String, bool, String)> = p["features"].as_array().into_iter().flatten().map(|f| {
        let name = match f["key"].as_str().unwrap_or("") {
            "lightbar" => tr("Barre lumineuse", "Light bar").to_string(),
            k => tx(&format!("session.gamepadFeatures.{k}")).to_string(),
        };
        let works = f["works"] == true;
        let why = if works { String::new() } else if f["why"] == "xbox" { tx("session.gamepadFeatures.notAsXbox").into() } else { tr("pas sur cet ordinateur", "not on this computer").into() };
        (name, works, why)
    }).collect();
    l.push((tx("session.gamepadFeatures.rumble").into(), true, String::new()));
    l
}
/// Les jeux voient cette manette comme une Xbox, dit l'ordinateur ; `None` : il ne le dit pas.
pub fn as_xbox(report: &Value, id: u32) -> Option<bool> {
    let p = report["pads"].as_array()?.iter().find(|p| p["id"] == id)?;
    p["seen"].as_str().map(|s| s == "xbox")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn les_deux_anciens_choix_se_reprennent() {
        assert_eq!((key("", true), key("", false), key("xbox", true), key("inconnu", true)), ("auto", "asis", "xbox", "auto"));
        assert_eq!((at("auto"), at("dualsense"), at("asis"), at("xbox")), (0, 1, 1, 2));
        assert_eq!([0, 1, 2, 9].map(of), ["auto", "dualsense", "xbox", "xbox"]);
        assert_eq!(["auto", "dualsense", "xbox", "asis"].map(former), [true, false, true, false]);
    }

    #[test]
    fn la_liste_vient_du_coeur() {
        crate::i18n::force_english(false);
        let pad = |seen: Value, f: Value| json!({ "pads": [{ "id": 0, "seen": seen, "features": f }] });
        let r = pad(json!("dualsense"), json!([{ "key": "gyroscope", "works": true, "why": null }, { "key": "adaptiveTriggers", "works": false, "why": "computer" }]));
        let l = features(&r, 0);
        assert_eq!(l.iter().map(|f| f.1).collect::<Vec<_>>(), [true, false, true]);
        assert_eq!((l[1].0.as_str(), l[1].2.as_str()), ("Gâchettes adaptatives", "pas sur cet ordinateur"));
        let r = pad(json!("xbox"), json!([{ "key": "touchpad", "works": false, "why": "xbox" }]));
        assert_eq!((features(&r, 0)[0].2.as_str(), as_xbox(&r, 0)), ("pas en Xbox", Some(true)));
        // Une Station qui ne dit rien : aucune promesse. Une autre manette non plus.
        let r = pad(Value::Null, json!([{ "key": "gyroscope", "works": true, "why": null }]));
        assert!(features(&r, 0).is_empty() && as_xbox(&r, 0).is_none() && features(&r, 1).is_empty() && features(&Value::Null, 0).is_empty());
    }
}
