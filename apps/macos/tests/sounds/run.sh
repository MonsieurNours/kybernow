#!/bin/bash
# Essai des sons de l'interface (KyberNow/Cristal/SonsRegles.swift, docs/sons.md) : qui se
# joue, quand, à quel volume. Rien ne s'entend, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -suppress-warnings -o "$WORK/sounds" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/SonsRegles.swift"
"$WORK/sounds" "$HERE/../../../../brand/v3/produits/sons"
