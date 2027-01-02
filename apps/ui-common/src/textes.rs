//! Les textes des écrans de la 0.90, lus dans les catalogues communs à toutes les apps (`apps/core/src/i18n/ecrans`).
//!
//! Une clé s'écrit `catalogue.chemin` : `tx("link.home.connect")`. Une clé absente se voit (`‹clé›`) et fait échouer les
//! essais ([`missing`]).

use crate::i18n::english;
use serde_json::Value;
use std::cell::RefCell;
use std::sync::OnceLock;

struct Files {
    fr: Vec<(&'static str, Value)>,
    en: Vec<(&'static str, Value)>,
}

macro_rules! files {
    ($($n:literal)*) => { Files {
        fr: vec![$(($n, serde_json::from_str(include_str!(concat!("../../core/src/i18n/ecrans/", $n, ".fr.json"))).unwrap())),*],
        en: vec![$(($n, serde_json::from_str(include_str!(concat!("../../core/src/i18n/ecrans/", $n, ".en.json"))).unwrap())),*],
    } };
}

fn files() -> &'static Files {
    static F: OnceLock<Files> = OnceLock::new();
    F.get_or_init(|| files!("link" "session" "settings" "games" "system" "linkos"))
}

thread_local! {
    static MISSING: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Les clés demandées et introuvables, depuis le dernier appel (essais, vitrine).
pub fn missing() -> Vec<String> {
    MISSING.with_borrow_mut(std::mem::take)
}

/// Les textes que l'app dit et que les maquettes n'ont pas : les catalogues se génèrent depuis elles (`brand/v3/tools/textes.mjs`).
const HERE: &[(&str, &str, &str)] = &[
    ("settings.value.reveil.0", "Autorisé", "Allowed"),
    ("settings.value.reveil.1", "Non autorisé", "Not allowed"),
    ("settings.scene.jours", "Aujourd’hui", "Today"),
    ("settings.guests.away", "Hors de chez vous, vous acceptez chaque invité avant qu’il entre.", "Away from home, you accept each guest before they come in."),
    ("settings.stationUpdate.away", "Vous pourrez redémarrer ou mettre à jour la Station une fois sur le même réseau.", "You can restart or update the Station once you’re on the same network."),
    ("games.hdr.page.0", "Tournage du 14 janvier", "Shoot on 14 January"),
    ("games.hdr.page.1", "Rendez-vous à 8 h au studio. Le camion de lumière arrive une demi-heure plus tôt, prévoir quelqu’un pour ouvrir le portail.", "Meet at 8:00 at the studio. The lighting van arrives half an hour earlier, someone should be there to open the gate."),
];

fn find(key: &str) -> Option<&'static Value> {
    let f = files();
    let (file, path) = key.split_once('.')?;
    let v = &(if english() { &f.en } else { &f.fr }).iter().find(|(n, _)| *n == file)?.1;
    path.split('.').try_fold(v, |v, k| v.get(k))
}

/// Un texte du catalogue, sinon un des nôtres.
fn text(key: &str) -> Option<&'static str> {
    find(key).and_then(Value::as_str).or_else(|| HERE.iter().find(|h| h.0 == key).map(|h| if english() { h.2 } else { h.1 }))
}

fn lost(key: &str) -> &'static str {
    MISSING.with_borrow_mut(|m| if !m.iter().any(|k| k == key) { m.push(key.to_string()) });
    Box::leak(format!("‹{key}›").into_boxed_str())
}

/// Les maquettes de la session mettent une espace insécable entière avant « : » ; les apps gardent la règle de la maison,
/// l'espace fine (docs/i18n.md). Le banc compare le reste : la vitrine écrit comme les maquettes.
#[cfg(feature = "vitrine")]
pub mod maquette {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    thread_local! {
        static ON: Cell<bool> = const { Cell::new(false) };
        static KEPT: RefCell<HashMap<&'static str, &'static str>> = RefCell::default();
    }
    pub fn wide_colons(on: bool) {
        ON.set(on);
    }
    pub(super) fn colons(t: &'static str) -> &'static str {
        if !ON.get() || !t.contains("\u{202f}:") { return t }
        KEPT.with_borrow_mut(|m| *m.entry(t).or_insert_with(|| Box::leak(t.replace("\u{202f}:", "\u{a0}:").into_boxed_str())))
    }
}

/// Un texte.
pub fn tx(key: &str) -> &'static str {
    #[cfg(feature = "vitrine")]
    if key.starts_with("session.") && let Some(t) = find(key).and_then(Value::as_str) { return maquette::colons(t) }
    text(key).unwrap_or_else(|| lost(key))
}

/// Un texte peut manquer : une aide facultative, par exemple.
pub fn maybe(key: &str) -> Option<&'static str> {
    text(key)
}

/// Un texte et ses variables : `txv("link.titles.sur", &[("n", nom)])`.
pub fn txv(key: &str, vars: &[(&str, &str)]) -> String {
    fill(tx(key), vars)
}

/// « d'Atelier », pas « de Atelier » : ce nom commence par une voyelle.
pub fn elides(name: &str) -> bool {
    name.chars().next().is_some_and(|c| "aeiouyàâäéèêëîïôöùûüœæ".contains(c.to_lowercase().next().unwrap_or(c)))
}

/// Ce texte avec ce nom, « de {n} » devenu « d'{n} » quand il le faut.
pub fn owned(key: &str, n: &str) -> String {
    let t = tx(key);
    let t = if !crate::i18n::english() && elides(n) { t.replace("de {n}", "d’{n}") } else { t.to_string() };
    fill(&t, &[("n", n)])
}

pub fn fill(t: &str, vars: &[(&str, &str)]) -> String {
    let mut o = String::with_capacity(t.len() + 16);
    let mut r = t;
    while let Some(i) = r.find('{') {
        o.push_str(&r[..i]);
        let Some(e) = r[i..].find('}') else { break };
        let name = &r[i + 1..i + e];
        match vars.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => o.push_str(v),
            None => o.push_str(&r[i..=i + e]),
        }
        r = &r[i + e + 1..];
    }
    o.push_str(r);
    o
}

/// Les textes d'une liste, dans l'ordre (`{"0": …, "1": …}`).
pub fn list(key: &str) -> Vec<&'static str> {
    let Some(Value::Object(m)) = find(key) else {
        let l: Vec<&str> = (0..).map_while(|i| text(&format!("{key}.{i}"))).collect();
        return if l.is_empty() { vec![lost(key)] } else { l };
    };
    let mut v: Vec<(usize, &str)> = m.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?))).collect();
    v.sort_unstable();
    v.into_iter().map(|(_, v)| v).collect()
}

/// Les clés d'un groupe, dans l'ordre du catalogue de l'app (alphabétique).
pub fn keys(key: &str) -> Vec<&'static str> {
    find(key).and_then(Value::as_object).map(|m| m.keys().map(String::as_str).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cles_et_variables() {
        crate::i18n::force_english(false);
        assert_eq!(tx("link.home.connect"), "Se connecter");
        assert_eq!(txv("link.titles.sur", &[("n", "Mac {n}")]), "Sur Mac {n}");
        assert_eq!(list("link.titles.useAsDisplay.cotes"), ["À gauche", "À droite"]);
        crate::i18n::force_english(true);
        assert_eq!(tx("link.home.connect"), "Connect");
        // Les nôtres ne doublent pas le catalogue.
        assert_eq!((tx("settings.value.reveil.1"), list("settings.value.reveil").len()), ("Not allowed", 2));
        assert!(HERE.iter().all(|h| find(h.0).is_none()));
        assert!(missing().is_empty());
        assert_eq!(tx("link.rien"), "‹link.rien›");
        assert_eq!(missing(), ["link.rien"]);
    }
}
