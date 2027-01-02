//! Les textes des écrans du système (icône, panneau, avis), tels que les maquettes les ont fixés : ils sont dans le
//! catalogue commun (`apps/core/src/i18n/ecrans/system.*.json`), pas dans celui de l'app.

use kybernow_core::i18n::{Catalog, Lang};

static SYSTEM: Catalog = Catalog::new(include_str!("../../core/src/i18n/ecrans/system.fr.json"), include_str!("../../core/src/i18n/ecrans/system.en.json"));

/// Le texte de `key` (`linkMenu.connect`…), « de {nom} » élidé en français.
pub fn text(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    crate::text::fill(&SYSTEM.tr(lang, key, &[]), params, lang == Lang::Fr)
}

static SESSION: Catalog = Catalog::new(include_str!("../../core/src/i18n/ecrans/session.fr.json"), include_str!("../../core/src/i18n/ecrans/session.en.json"));

/// Le même, pour les écrans d'une session (`continueOn.theSessionContinuesOn`…).
pub fn session(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    crate::text::fill(&SESSION.tr(lang, key, &[]), params, lang == Lang::Fr)
}

static LINK: Catalog = Catalog::new(include_str!("../../core/src/i18n/ecrans/link.fr.json"), include_str!("../../core/src/i18n/ecrans/link.en.json"));

/// Le même, pour les écrans de l'app (`titles.useAsDisplay.fin`…).
pub fn link(lang: Lang, key: &str, params: &[(&str, &str)]) -> String {
    crate::text::fill(&LINK.tr(lang, key, &[]), params, lang == Lang::Fr)
}

/// Pourquoi un titre de `computer` ne s'ouvre pas d'ici, avec les mots de sa rangée ; rien : il s'ouvre. `can_launch` : ce
/// que sa liste permet à cet appareil, faux sans liste.
pub fn closed_title(lang: Lang, computer: &str, can_launch: bool, lent: bool) -> Option<String> {
    if !can_launch {
        return Some(link(lang, "titles.inviteT", &[("personne", computer)]));
    }
    lent.then(|| link(lang, "titles.prete", &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_titre_ferme_dit_pourquoi() {
        assert_eq!(closed_title(Lang::Fr, "Atelier", true, false), None);
        assert_eq!(closed_title(Lang::Fr, "Atelier", false, false).as_deref(), Some("Atelier vous montre ses jeux et ses apps."));
        assert_eq!(closed_title(Lang::En, "Atelier", true, true).as_deref(), Some("Take the computer back to open a title."));
        assert!(closed_title(Lang::Fr, "Atelier", false, true).is_some());
    }
}
