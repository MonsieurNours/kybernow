#!/bin/bash
# Essai des règles « rien ne s'affiche depuis 2 s » (KyberNow/Cristal/EcranRegles.swift). Aucune fenêtre.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -suppress-warnings -D ECRAN_REGLES_SEULES -o "$WORK/essai" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/EcranRegles.swift" "$HERE/../../KyberKit/LatencyReporting.swift"
"$WORK/essai"
