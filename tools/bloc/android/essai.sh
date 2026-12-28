#!/bin/bash
# Construit l'écran d'essai du bloc pour Android : la vraie vue de l'app, le
# moteur seul en bibliothèque native. Ni Kyber, ni l'app, ni le dépôt ne sont touchés.
#
#   tools/bloc/android/essai.sh [dossier]    rend l'APK ; `cas` et `essai` pour adb shell à côté
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
D="${1:-$(mktemp -d)}"; mkdir -p "$D/lib" "$D/assets/bloc" "$D/jniLibs/arm64-v8a"; D="$(cd "$D" && pwd)"
P=../../../brand/v3/produits
cp $P/plongee/textures/960/*.webp $P/plongee/images/{g,d,sol,p}-*.webp $P/stele/*.webp $P/plongee/reference/entree.webp "$D/assets/bloc/"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
[ -n "${JAVA_HOME:-}" ] || export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
CC="$(ls "$ANDROID_HOME"/ndk/*/toolchains/llvm/prebuilt/*/bin/aarch64-linux-android29-clang | tail -1)"
command -v rustc >/dev/null || PATH="$(ls -d "$HOME"/.rustup/toolchains/1.89*/bin | head -1):$PATH"
R=(rustc --edition 2024 -O --target aarch64-linux-android -C "linker=$CC"); B=../../../apps
"${R[@]}" --crate-type rlib --crate-name kybernow_rules $B/core/rules/src/lib.rs --out-dir "$D/lib"
"${R[@]}" --crate-type cdylib --crate-name kybernow_block --cfg 'feature="android"' -C link-arg=-Wl,-z,max-page-size=16384 $B/block/src/lib.rs --extern kybernow_rules="$D/lib/libkybernow_rules.rlib" --out-dir "$D/jniLibs/arm64-v8a"
"${R[@]}" --crate-type rlib --crate-name kybernow_block $B/block/src/lib.rs --extern kybernow_rules="$D/lib/libkybernow_rules.rlib" --out-dir "$D/lib"
"${R[@]}" $B/block/examples/cas.rs -L "$D/lib" --extern kybernow_block="$D/lib/libkybernow_block.rlib" -o "$D/cas"
"$B/android/gradlew" -q -p . -Psortie="$D" --project-cache-dir "$D/gradle" ${HORS_LIGNE:+--offline} :app:assembleDebug
echo "$D/app/outputs/apk/debug/app-debug.apk"
