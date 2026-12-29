#!/bin/bash
# Essai de l'icône près de l'horloge et du premier lancement (Cristal/HorlogeRegles.swift,
# PremierRegles.swift). Rien ne s'affiche, rien ne sort sur le réseau, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../../KyberNow/Cristal"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -module-name KyberKit -suppress-warnings -o "$WORK/clock" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APP/HorlogeRegles.swift" "$APP/PremierRegles.swift" "$APP/ParcoursRegles.swift"
"$WORK/clock"
