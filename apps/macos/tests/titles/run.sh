#!/bin/bash
# Essai des règles des jeux et des apps à l'accueil (KyberNow/Cristal/TitresRegles.swift) :
# rangée, recherche, clic sur un titre, titre gardé pendant le réveil.
# Rien ne s'affiche, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -swift-version 5 -o "$WORK/titles" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/TitresRegles.swift"
"$WORK/titles"
