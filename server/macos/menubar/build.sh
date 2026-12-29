#!/bin/bash
# Compile l'icône de la barre des menus de KyberNow Station (exécutable
# principal de « KyberNow Station.app ») dans build/. La signature se fait
# avec le paquet entier (server/macos/scripts/build-station-app.sh).
#
#   build.sh              l'icône ; sa dernière ligne : le chemin de l'exécutable
#   build.sh --essai      une icône d'essai, qui ne touche à aucun service (essai.sh)
#   build.sh --resources <dossier>   les fichiers du panneau et les icônes, à
#                         mettre dans Contents/Resources
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"

if [ "${1:-}" = "--resources" ]; then
    OUT="$2"
    mkdir -p "$OUT/panel" "$OUT/icons"
    cp "$ROOT"/server/tray/panel/{index.html,panel.css,panel.js} "$ROOT"/brand/v3/produits/web/{kybernow.css,symboles.js,mouvement.js} "$OUT/panel/"
    cp "$ROOT/brand/v3/fonts/web/Archivo-wdth-wght.woff2" "$OUT/panel/archivo.woff2"
    cp "$ROOT/brand/v3/fonts/web/MartianMono-wdth-wght.woff2" "$OUT/panel/martian.woff2"
    cp "$ROOT"/brand/v3/produits/icones-systeme/mac/modeles/station-*.png "$OUT/icons/"
    cp "$ROOT/brand/v3/produits/sons/knock.wav" "$OUT/"
    exit 0
fi

export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
FLAGS=()
OUT="$HERE/build/KyberNow Station"
if [ "${1:-}" = "--essai" ]; then
    FLAGS=(-D ESSAI)
    OUT="$HERE/build/KyberNow Station (essai)"
fi
mkdir -p "$HERE/build"
# Ce que l'icône montre : le même code que sous Windows et Linux.
(cd "$ROOT/server/tray/view" && MACOSX_DEPLOYMENT_TARGET=15.0 cargo build --release --quiet)
swiftc -O -target arm64-apple-macos15.0 ${FLAGS[@]+"${FLAGS[@]}"} -import-objc-header "$HERE/station-view.h" \
    "$HERE/main.swift" "$HERE/Model.swift" "$HERE/View.swift" "$HERE/Panel.swift" "$HERE/Station.swift" "$HERE/Permissions.swift" \
    "$HERE/Icon.swift" "$HERE/Strings.swift" "$HERE/Notify.swift" "$HERE/Camera.swift" "$HERE/Single.swift" \
    "$ROOT/server/tray/view/target/release/libstation_view.a" -o "$OUT"
"$OUT" --check-strings
"$OUT" --check-instance
echo "$OUT"
