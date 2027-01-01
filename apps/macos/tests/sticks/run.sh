#!/bin/bash
# Un stick corrigé le reste au lancement suivant, sans rouvrir la page « Manettes ».
# Rien ne s'affiche, aucune manette. Bibliothèques : Vendor/, ou KYBERNOW_LIB
# (dossier de libkybernow), KYBERNOW_INCLUDE (en-têtes) et KYBERNOW_LDFLAGS.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; MAC="$HERE/../.."
LIB="${KYBERNOW_LIB:-$MAC/Vendor/Frameworks}"; INC="${KYBERNOW_INCLUDE:-$MAC/Vendor/include $MAC/Vendor/KyberNow/include}"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
for f in pyrowave_common.mm pyrowave_decoder.mm pyrowave_bitstream.cpp; do
    xcrun clang++ -std=c++17 -O1 -fobjc-arc -w -c "$MAC/PyroWave/upstream/$f" -o "$WORK/$f.o"
done
I=(); for d in $INC; do I+=(-I "$d"); done
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -suppress-warnings -module-name KyberKit "${I[@]}" -I "$MAC/PyroWave/module" \
    -L "$LIB" -lkybernow -Xlinker -rpath -Xlinker "$LIB" -framework Metal -framework IOSurface -lc++ ${KYBERNOW_LDFLAGS:-} "$WORK"/*.o -o "$WORK/sticks" "$HERE/main.swift" "$MAC"/KyberKit/*.swift
"$WORK/sticks" garde
"$WORK/sticks" relance
