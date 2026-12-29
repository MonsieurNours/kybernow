//! Ce que l'icône demande au système : les services de la Station, les
//! messages, les notifications. Une version par système, mêmes fonctions.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(windows)]
mod pictures;
#[cfg(windows)]
mod toast;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
