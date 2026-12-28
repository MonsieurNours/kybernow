//! Le bloc de cristal et la plongée (docs/plongee.md) hors des pages.
//!
//! - [`gl`] : le moteur OpenGL ES 3 (ou OpenGL 3), dessiné dans le contexte
//!   courant de l'app : le rendu de SDL sous Linux et sur LG, une vue d'Android.
//! - [`capi`] : l'état commun ([`kybernow_rules::block`], et [`steps`]) par un pont C, pour le
//!   moteur Metal des apps Apple (apps/apple/Block).
//! - [`android`] : les deux, par JNI, pour `BlockView.kt`.
//!
//! Le programme de dessin est le même partout : `brand/v3/source/plongee`.

pub mod gl;

#[cfg(feature = "android")]
pub mod android;
#[cfg(feature = "capi")]
pub mod capi;

pub use kybernow_rules::block::*;
/// Les étapes d'une connexion.
pub use kybernow_rules::steps;
