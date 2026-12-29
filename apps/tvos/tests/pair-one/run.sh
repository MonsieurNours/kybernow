#!/bin/bash
# Essai de l'ajout par code (KyberNowTV/PairOne.swift) face à des ordinateurs simulés :
# la demande ne part qu'à celui qu'on a choisi. Rien ne sort sur le réseau.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; ROOT="$HERE/../../../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -D DEBUG -module-name KyberKit -suppress-warnings -o "$WORK/pair" \
    "$HERE/main.swift" "$ROOT/apps/tvos/KyberNowTV/PairOne.swift" "$ROOT/apps/macos/KyberNow/Cristal/ParcoursRegles.swift"
"$WORK/pair"
