//! Une DualSense entière pour les jeux de l'ordinateur : touches, capteurs,
//! gâchettes, et sa carte son (vibrations fines, haut-parleur), que ni uhid ni
//! CoreHID ne savent créer (docs/dualsense.md, « Son de la manette »).

mod alarm;
pub mod descriptors;
pub mod usbip;
#[cfg(unix)]
pub mod helper;
#[cfg(windows)]
pub mod windows;
