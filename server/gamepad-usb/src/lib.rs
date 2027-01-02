//! Une DualSense entière pour les jeux de l'ordinateur : touches, capteurs,
//! gâchettes, et sa carte son (vibrations fines, haut-parleur), que ni uhid ni
//! CoreHID ne savent créer (docs/dualsense.md, « Son de la manette »).

mod alarm;
#[cfg(windows)]
mod default_sound;
pub mod descriptors;
pub mod usbip;
pub mod helper;
#[cfg(windows)]
pub mod windows;
