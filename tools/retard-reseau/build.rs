//! Reprend le code qui tourne sur la Station et dans les apps, sans le copier
//! dans le dépôt : la file de l'image et le plancher de Cubic (kymux, une fois
//! les correctifs posés), la réparation, le débit automatique (apps/core).
//! `KYMUX` : un autre dossier que celui de third_party.
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=KYMUX");
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = here.join("../..");
    let kymux = std::env::var_os("KYMUX")
        .map_or_else(|| root.join("third_party/kyber-desktop/kysdk/kymux"), PathBuf::from);
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    for (from, to) in [
        (kymux.join("kynet/src/flow.rs"), "flow.rs"),
        (kymux.join("kynet/src/driver/congestion.rs"), "congestion.rs"),
        (kymux.join("kyproto/src/picture_queue.rs"), "picture_queue.rs"),
        (kymux.join("kyproto/src/feedback/repair.rs"), "repair.rs"),
        (root.join("apps/core/src/adaptive.rs"), "adaptive.rs"),
    ] {
        take(&from, &out.join(to));
    }
}

/// `include!` refuse les commentaires de module (`//!`) : ils deviennent de
/// simples commentaires, et les essais unitaires restent chez eux.
fn take(from: &Path, to: &Path) {
    println!("cargo:rerun-if-changed={}", from.display());
    let text = std::fs::read_to_string(from).unwrap_or_else(|e| {
        panic!("{} : {e}. Les correctifs de Kyber sont-ils posés (KYMUX) ?", from.display())
    });
    let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
    let text: Vec<String> =
        text.lines().map(|l| l.strip_prefix("//!").map_or(l.into(), |r| format!("//{r}"))).collect();
    std::fs::write(to, text.join("\n")).unwrap();
}
