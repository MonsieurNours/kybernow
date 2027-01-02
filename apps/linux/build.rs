//! Compilation de l'app Linux (dans le SDK de freedesktop, par flatpak-builder,
//! ou sur un Linux de développement ; voir apps/linux/README.md) :
//!
//! - fonctions vides de VLC : kyvlcplayer (dépendance de kyclient) référence
//!   libvlc, que l'app n'appelle jamais (l'image et le son vont à l'app par le
//!   correctif 0001), comme sur Android, iOS et webOS ;
//! - libopus (moteur de son du cœur) et SDL2 par pkg-config, liées
//!   dynamiquement (le runtime de freedesktop les fournit) ;
//! - FFmpeg réduit au décodage (H.264, HEVC, AV1 par VA-API, H.264 et HEVC
//!   par le processeur ; avec `KYBERNOW_V4L2_REQUEST=1`, le FFmpeg de
//!   Raspberry Pi et son HEVC V4L2 request, lié à libudev), en statique,
//!   derrière `src/native/decoder.c` ;
//! - libva et libdrm (runtime) : sonde des décodeurs, du VRR et des modes de
//!   l'écran, `src/native/` ;
//! - HDR sur Wayland (`src/native/wayland_hdr.c`, `hdr_gl.c`) : libwayland-client,
//!   libwayland-egl, EGL et OpenGL ES 2, et les en-têtes de SDL2 (fenêtre
//!   Wayland de SDL) ; le code des protocoles `color-management-v1` et
//!   `viewporter` (wayland-protocols 1.45) est déjà produit par wayland-scanner
//!   dans `src/native/wayland`.
//! - PyroWave (`src/native/pyrowave.c`, docs/pyrowave-client-linux.md) :
//!   l'en-tête de l'API C et ceux de Vulkan, posés dans le préfixe par
//!   build.sh ; la bibliothèque est chargée au lancement (dlopen, `-ldl`).
//!   Sans eux, `pyrowave_none.c` : PyroWave indisponible.
//! - stylet (`src/native/pen.c`) : `tablet-v2` (wayland-protocols 1.45, même
//!   dossier) et XInput2, dont seuls les en-têtes servent à la compilation
//!   (libX11 et libXi sont chargées à l'exécution, comme par SDL).

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/native");
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    println!("cargo:rerun-if-env-changed=KYBERNOW_PREFIX");
    println!("cargo:rerun-if-env-changed=KYBERNOW_V4L2_REQUEST");
    println!("cargo:rerun-if-env-changed=KYBERNOW_CHECK_ONLY");
    // `KYBERNOW_CHECK_ONLY=1 cargo check` : le Rust de l'app entière vérifié sans FFmpeg, SDL ni Wayland (sur le
    // Mac, par exemple) ; rien n'est compilé en C, rien ne se lie.
    if env::var("CARGO_FEATURE_DEVICE").is_err() || env::var("KYBERNOW_CHECK_ONLY").is_ok_and(|v| v == "1") {
        return;
    }
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    // VLC : une fonction vide par fonction `libvlc_*` de vlc-rs.
    let vlc_rs = manifest.join("../../third_party/kyber-desktop/kysdk/kymedia/subprojects/vlc-rs/src");
    let mut names = Vec::new();
    collect(&vlc_rs, &mut names);
    names.sort();
    names.dedup();
    assert!(!names.is_empty(), "aucune fonction libvlc_ trouvée dans {}", vlc_rs.display());
    let mut c = String::from("// Généré par apps/linux/build.rs : VLC n'est jamais appelé sur Linux.\n");
    for n in &names {
        c.push_str(&format!("void *{n}(void) {{ return 0; }}\n"));
    }
    fs::write(out.join("vlc_stubs.c"), c).unwrap();
    // En fin de ligne (link-arg), après les rlibs de vlc-rs et kyvlcplayer qui
    // les appellent : en `-l`, l'archive passe avant elles et l'éditeur de liens
    // n'en retient rien.
    cc::Build::new().file(out.join("vlc_stubs.c")).warnings(false).cargo_metadata(false).compile("kybernow_vlc_stubs");
    println!("cargo:rustc-link-arg={}", out.join("libkybernow_vlc_stubs.a").display());

    // FFmpeg (statique) : préfixe posé par scripts/build.sh.
    let prefix = PathBuf::from(env::var("KYBERNOW_PREFIX").expect("KYBERNOW_PREFIX (posé par apps/linux/scripts/build.sh)"));
    // Ce que build.sh pose dans le préfixe après une première compilation (PyroWave, FFmpeg refait) : revu.
    for f in ["include/pyrowave/pyrowave.h", "include/vulkan/vulkan.h", "lib/libavcodec.a", "lib/libavutil.a"] {
        println!("cargo:rerun-if-changed={}", prefix.join(f).display());
    }
    let va = pkg_config::Config::new().cargo_metadata(false).probe("libva").expect("libva introuvable (pkg-config libva)");
    let drm = pkg_config::Config::new().cargo_metadata(false).probe("libdrm").expect("libdrm introuvable (pkg-config libdrm)");
    let mut hdr_libs = Vec::new();
    for lib in ["wayland-client", "wayland-egl", "egl", "glesv2", "sdl2"] {
        hdr_libs.push(pkg_config::Config::new().cargo_metadata(false).probe(lib).unwrap_or_else(|e| panic!("{lib} introuvable ({e})")));
    }
    // Le FFmpeg de Raspberry Pi (build.sh --rpi) : hwaccel HEVC V4L2 request, avec libudev.
    let v4l2_request = env::var("KYBERNOW_V4L2_REQUEST").is_ok_and(|v| v == "1");
    let mut native = cc::Build::new();
    native
        .file("src/native/decoder.c")
        .file("src/native/display.c")
        .file("src/native/hdr_gl.c")
        .file("src/native/upscale_gl.c")
        .file("src/native/wayland_hdr.c")
        .file("src/native/wayland/color-management-v1.c")
        .file("src/native/wayland/viewporter.c")
        .file("src/native/pen.c")
        .file("src/native/seen.c")
        .file("src/native/camera.c")
        .file("src/native/wayland/tablet-v2.c")
        .include(prefix.join("include"))
        .flag_if_supported("-Wno-deprecated-declarations")
        .opt_level(2)
        .cargo_metadata(false);
    if v4l2_request {
        native.define("KN_V4L2_REQUEST", None);
    }
    if prefix.join("include/pyrowave/pyrowave.h").is_file() && prefix.join("include/vulkan/vulkan.h").is_file() {
        native.file("src/native/pyrowave.c");
        native.define("KN_PYROWAVE_DIR", Some(format!("\"{}\"", prefix.join("lib").display()).as_str()));
    } else {
        native.file("src/native/pyrowave_none.c");
    }
    for p in va.include_paths.iter().chain(drm.include_paths.iter()).chain(hdr_libs.iter().flat_map(|l| l.include_paths.iter())) {
        native.include(p);
    }
    native.compile("kybernow_native");
    println!("cargo:rustc-link-arg={}", out.join("libkybernow_native.a").display());
    // Après l'objet qui les appelle, dans l'ordre des dépendances (libavcodec.pc).
    for lib in ["avcodec", "avutil"] {
        println!("cargo:rustc-link-arg={}", prefix.join(format!("lib/lib{lib}.a")).display());
    }
    println!("cargo:rustc-link-arg=-lva");
    println!("cargo:rustc-link-arg=-lva-drm");
    println!("cargo:rustc-link-arg=-ldrm");
    for lib in ["wayland-client", "wayland-egl", "EGL", "GLESv2"] {
        println!("cargo:rustc-link-arg=-l{lib}");
    }
    if v4l2_request {
        println!("cargo:rustc-link-arg=-ludev");
    }
    // Stylet sous X11 (src/native/pen.c) : libX11 et libXi chargées à l'exécution.
    println!("cargo:rustc-link-arg=-ldl");
    println!("cargo:rustc-link-arg=-lm");
    println!("cargo:rustc-link-arg=-lpthread");
    // aarch64 : GCC compile les opérations atomiques de FFmpeg en appels à
    // libgcc (`__aarch64_ldadd4_acq_rel`, -moutline-atomics), statique.
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
        println!("cargo:rustc-link-arg=-lgcc");
    }

    if let Err(e) = pkg_config::Config::new().probe("opus") {
        panic!("libopus introuvable ({e})");
    }
    if let Err(e) = pkg_config::Config::new().probe("sdl2") {
        panic!("SDL2 introuvable ({e})");
    }
    println!("cargo:rerun-if-changed={}", vlc_rs.display());
}

fn collect(dir: &std::path::Path, names: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, names);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            for part in text.split("pub fn ").skip(1) {
                let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                if name.starts_with("libvlc_") {
                    names.push(name);
                }
            }
        }
    }
}
