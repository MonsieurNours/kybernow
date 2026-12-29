#!/bin/bash
# Essai des règles des réglages de l'ordinateur (KyberNow/Cristal/ReglagesRegles.swift) :
# droits, prêt, mise à jour de loin, changements rapprochés, vidéos reçues.
# Rien ne s'affiche, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -swift-version 5 -o "$WORK/settings" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/ReglagesRegles.swift"
"$WORK/settings"
