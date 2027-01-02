//! L'aide de la Station Windows : tient une DualSense USB pour kynput, qui la
//! lance pour chaque manette PlayStation (docs/dualsense.md, « Station Windows »).
//! Sa fin débranche la manette. Sous Linux, c'est `kyber-admin gamepad serve`.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    if let Err(e) = kybernow_gamepad_usb::helper::serve() {
        eprintln!("manette USB : {e}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Station Windows seulement ; sous Linux : kyber-admin gamepad serve");
    std::process::exit(2);
}
