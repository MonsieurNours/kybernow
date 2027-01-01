#!/bin/bash
# Une surimpression sur la vidéo peut-elle bloquer un écran ? Voir main.swift.
# Sans rien : compile et vérifie les règles d'arrêt, sans ouvrir de fenêtre.
# Avec des options, elles vont au programme : une fenêtre ne s'ouvre qu'avec --accord.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -O -suppress-warnings -swift-version 5 -target "$(uname -m)-apple-macos14.0" -o "$WORK/surimpression" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/PaintVeil.swift"
if [ $# = 0 ]; then "$WORK/surimpression" --verifie; else "$WORK/surimpression" "$@"; fi
