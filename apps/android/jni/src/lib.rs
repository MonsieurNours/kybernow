//! Pont JNI du cœur KyberNow pour l'app Android (`libkybernow.so`), voir
//! apps/android/README.md. L'équivalent du pont C des apps Apple
//! (`apps/apple`), pour Kotlin : la console (Admin), la session, les
//! entrées. Le décodage de l'image (MediaCodec) et la sortie du son (AAudio)
//! sont ici aussi, en Rust : le chemin chaud ne passe jamais par Java.
//!
//! Hors d'Android la crate se réduit aux règles pures (`hdr`), essayées par
//! `cargo test` : le reste de l'espace de travail se compile sans le NDK.

#[cfg(target_os = "android")]
mod account;
#[cfg(target_os = "android")]
mod audio;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod autotest;
/// « Recevoir d'un autre appareil » : le paquet rapproché par le cœur.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod bundle;
/// Le bloc de cristal (docs/plongee.md) : ses fonctions JNI, appelées par `block/NativeBlock.kt`.
#[cfg(target_os = "android")]
pub use kybernow_block::android as block;
/// Caméra de l'appareil vers l'ordinateur (docs/webcam.md).
#[cfg(target_os = "android")]
mod camera;
#[cfg(target_os = "android")]
mod computer;
/// Ce que l'appareil a retenu de ses décodeurs.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod decoders;
/// L'image agrandie à la taille de l'écran (docs/agrandissement.md).
#[cfg(target_os = "android")]
mod enlarge;
#[cfg(target_os = "android")]
mod enlarge_gl;
#[cfg(target_os = "android")]
mod exports;
/// La surface retirée, attendue (AND-04).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod gate;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod hdr;
#[cfg(target_os = "android")]
mod invite;
#[cfg(target_os = "android")]
mod jvm;
/// Journal de l'app : logcat, fichier tournant, crochet de panique (AND-01).
mod journal;
#[cfg(target_os = "android")]
mod lend;
#[cfg(target_os = "android")]
mod media;
/// Les appareils proches (docs/ecran-en-plus.md).
#[cfg(target_os = "android")]
mod near;
#[cfg(target_os = "android")]
mod playstation;
/// Les images à écarter jusqu'à Android 11, essayées hors d'Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod pacing;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod pyrowave;
#[cfg(target_os = "android")]
mod recording;
mod titles;
/// Les objets rendus à Kotlin, par numéro (AND-10).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod registry;
#[cfg(target_os = "android")]
mod relay;
#[cfg(target_os = "android")]
mod session;
#[cfg(target_os = "android")]
mod share;
/// La taille du tampon de sortie du son, essayée hors d'Android.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod tuner;
#[cfg(target_os = "android")]
mod update;
#[cfg(target_os = "android")]
mod video;
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
mod welcome;
