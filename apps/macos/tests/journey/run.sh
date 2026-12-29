#!/bin/bash
# Essai des premiers pas (KyberNow/Cristal/ParcoursModel.swift, ParcoursRegles.swift,
# KyberNow/SignInTurn.swift) : le vrai parcours, face à des ordinateurs simulés.
# Rien ne s'affiche, rien ne sort sur le réseau, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../../KyberNow"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
python3 "$HERE/entrees.py" "$APP"
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -D DEBUG -module-name KyberKit -suppress-warnings -o "$WORK/journey" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APP/Cristal/ParcoursModel.swift" "$APP/Cristal/ParcoursRegles.swift" "$APP/SignInTurn.swift" "$APP/Cristal/SonsRegles.swift"
"$WORK/journey"
