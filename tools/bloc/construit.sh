#!/bin/bash
# Compile le calcul commun et le moteur OpenGL seuls, avec rustc : ni sources de
# Kyber, ni cargo, ni Vendor.
#
#   tools/bloc/construit.sh <sortie> [cible]    libkybernow_block.a (pont C) ; sur la machine même, les outils `cas` et `essai`
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
O="$1"; CIBLE="${2:-}"
command -v rustc >/dev/null || PATH="$(ls -d "$HOME"/.rustup/toolchains/1.89*/bin | head -1):$PATH"
R=(rustc --edition 2024 -O)
[ -n "$CIBLE" ] && R+=(--target "$CIBLE")
mkdir -p "$O"
case "$CIBLE" in
*tvos*)
    # Rust ne livre pas sa bibliothèque pour tvOS : la version de développement la compile, comme pour l'app
    # (apps/apple/scripts/build-apple-mobile.sh). Un espace de travail jetable, car celui d'apps/ demande Kyber.
    T="$O/cargo"; mkdir -p "$T/rules" "$T/block"
    printf '[workspace]\nmembers = ["rules", "block"]\nresolver = "3"\n[profile.release]\npanic = "abort"\n' > "$T/Cargo.toml"
    printf '[package]\nname = "kybernow-rules"\nversion = "0.0.0"\nedition = "2024"\n[lib]\npath = "%s"\n' "$PWD/apps/core/rules/src/lib.rs" > "$T/rules/Cargo.toml"
    printf '[package]\nname = "kybernow-block"\nversion = "0.0.0"\nedition = "2024"\n[features]\ncapi = []\nandroid = []\n[dependencies]\nkybernow-rules = { path = "../rules" }\n[lib]\npath = "%s"\ncrate-type = ["staticlib"]\n' "$PWD/apps/block/src/lib.rs" > "$T/block/Cargo.toml"
    N="$(ls -d "$HOME"/.rustup/toolchains/nightly*/bin | head -1)"
    PATH="$N:$PATH" cargo build -q --release --manifest-path "$T/Cargo.toml" --target-dir "$O/target" --target "$CIBLE" -p kybernow-block --features capi -Z build-std=std,panic_abort
    cp "$O/target/$CIBLE/release/libkybernow_block.a" "$O/"
    exit ;;
esac
"${R[@]}" --crate-type rlib --crate-name kybernow_rules apps/core/rules/src/lib.rs --out-dir "$O"
"${R[@]}" --crate-type staticlib --crate-name kybernow_block --cfg 'feature="capi"' -C panic=abort apps/block/src/lib.rs --extern kybernow_rules="$O/libkybernow_rules.rlib" --out-dir "$O"
if [ -z "$CIBLE" ]; then
    "${R[@]}" --crate-type rlib --crate-name kybernow_block apps/block/src/lib.rs --extern kybernow_rules="$O/libkybernow_rules.rlib" --out-dir "$O"
    for e in cas essai; do "${R[@]}" "apps/block/examples/$e.rs" -L "$O" --extern kybernow_block="$O/libkybernow_block.rlib" -o "$O/$e"; done
fi
