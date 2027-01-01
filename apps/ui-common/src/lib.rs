//! L'interface commune des apps KyberNow Link sur Linux (bureau, Steam Deck,
//! salon, Link OS) et sur les téléviseurs LG (LINAPP-42, WEBOS-26) : ce que
//! les deux interfaces écrivaient chacune, mot pour mot. Comme elles, la
//! caisse se compile sans le cœur ni SDL (captures, essais sur le Mac) ; les
//! règles pures viennent de `kybernow-rules`, les textes du cœur de son
//! catalogue, lu tel quel ([`i18n::core_text`]).
//!
//! - [`i18n`] : la langue de l'app (Auto, français, anglais), `tr`, nombres.
//! - [`time`] : heure locale, jours, mois, dates des créneaux et du test Auto.
//! - [`autotest`] : le panneau du test du profil Auto (étapes, résumé, textes).
//! - [`station_offer`] : la mise à jour des Stations proposée par l'app.
//! - [`share`], [`lend`] : ce que l'interface montre du partage et du prêt.
//! - [`shortcuts`] : la liste des raccourcis, l'avis bref et leurs textes (règles et catalogue du cœur).
//! - [`cristal`] : le socle visuel de la 0.90 (styles, mise en page, lettres, dessin).
//! - [`textes`] : les textes des écrans de la 0.90 ; [`vues`] : ces écrans.
//! - `ecran` (fonctionnalité `bloc`) : ces écrans et le bloc dans une fenêtre dessinée par la carte graphique.
//! - `from_core` (fonctionnalité `core`, pour la couche appareil) : ce que le
//!   cœur dit, dans ces types.

pub mod appli;
pub mod autotest;
pub mod comparaison;
pub mod computer;
pub mod computer_page;
pub mod cristal;
pub mod definitions;
#[cfg(feature = "bloc")]
pub mod ecran;
pub mod eteint;
#[cfg(feature = "core")]
pub mod computer_core;
#[cfg(feature = "core")]
pub mod from_core;
pub mod i18n;
pub mod images;
pub mod lend;
pub mod near;
#[cfg(feature = "core")]
pub mod near_core;
pub mod pad_view;
pub mod pairing;
pub mod share;
pub mod shortcuts;
pub mod sons;
#[cfg(feature = "core")]
pub mod sticks;
pub mod station_offer;
pub mod textes;
pub mod titles;
pub mod time;
#[cfg(feature = "vitrine")]
pub mod vitrine;
pub mod vues;
