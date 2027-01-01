//! L'ajout d'un ordinateur : pourquoi une demande s'arrête, dite avec les mêmes mots dans toutes les apps.

use crate::i18n::tr;

/// Pourquoi une demande d'ajout s'arrête.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairEnd {
    Refused,
    /// Personne n'a répondu à temps.
    Expired,
    TooMany,
    /// L'ordinateur ne répond pas.
    Silent,
    /// Une Station trop ancienne.
    Old,
    /// Ce que dit la Station, ou le certificat qui a changé.
    Said(String),
}

impl PairEnd {
    pub fn text(&self) -> String {
        match self {
            PairEnd::Refused => tr("Code refusé dans Admin", "Code refused in Admin").into(),
            PairEnd::Expired => tr("La demande a expiré", "The request has expired").into(),
            PairEnd::TooMany => tr("Trop de demandes en peu de temps. Réessayez dans quelques minutes.", "Too many requests in a short time. Try again in a few minutes.").into(),
            PairEnd::Silent => crate::textes::tx("link.start.address.nothingAnswersAtThisAddress").into(),
            PairEnd::Old => tr("Aucune Station n'a reçu le code : est-elle à jour, sur ce réseau ?", "No Station got the code: is it up to date, on this network?").into(),
            PairEnd::Said(s) => s.clone(),
        }
    }
}

/// L'app ne cherche rien sur le réseau (`KYBERNOW_NO_DISCOVERY`) : ni ordinateur, ni console. Pour tout essai chez
/// quelqu'un, dont les ordinateurs ne doivent rien recevoir. La vitrine du banc et les captures n'ont, elles, aucun code
/// de réseau.
pub fn hidden_network() -> bool {
    hides_network(std::env::var("KYBERNOW_NO_DISCOVERY").ok().as_deref())
}
pub fn hides_network(v: Option<&str>) -> bool {
    v.is_some_and(|v| !matches!(v.trim(), "" | "0"))
}
