//! Les textes des écrans du système (icône, panneau, avis), tels que les maquettes les ont fixés : ils sont dans le
//! catalogue commun (`apps/core/src/i18n/ecrans/system.*.json`), pas dans celui de l'app.

use kybernow_core::i18n::{Catalog, Lang};

static SYSTEM: Catalog = Catalog::new(include_str!("../../core/src/i18n/ecrans/system.fr.json"), include_str!("../../core/src/i18n/ecrans/system.en.json"));

/// Le texte de `key` (`linkMenu.connect`…), « de {nom} » élidé en français.
pub fn text(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    crate::text::fill(&SYSTEM.tr(lang, key, &[]), params, lang == Lang::Fr)
}

static LINK: Catalog = Catalog::new(include_str!("../../core/src/i18n/ecrans/link.fr.json"), include_str!("../../core/src/i18n/ecrans/link.en.json"));

/// Le même, pour les écrans de l'app (`titles.useAsDisplay.fin`…).
pub fn link(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    crate::text::fill(&LINK.tr(lang, key, &[]), params, lang == Lang::Fr)
}
