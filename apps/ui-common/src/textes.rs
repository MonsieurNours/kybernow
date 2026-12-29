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

fn find(key: &str) -> Option<&'static Value> {
    let f = files();
    let (file, path) = key.split_once('.')?;
    let v = &(if english() { &f.en } else { &f.fr }).iter().find(|(n, _)| *n == file)?.1;
    path.split('.').try_fold(v, |v, k| v.get(k))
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
    find(key).and_then(Value::as_str).unwrap_or_else(|| lost(key))
}

/// Un texte peut manquer : une aide facultative, par exemple.
pub fn maybe(key: &str) -> Option<&'static str> {
    find(key).and_then(Value::as_str)
}

/// Un texte et ses variables : `txv("link.titles.sur", &[("n", nom)])`.
pub fn txv(key: &str, vars: &[(&str, &str)]) -> String {
    fill(tx(key), vars)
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
    let Some(Value::Object(m)) = find(key) else { return vec![lost(key)] };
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
        assert!(missing().is_empty());
        assert_eq!(tx("link.rien"), "‹link.rien›");
        assert_eq!(missing(), ["link.rien"]);
    }
}
