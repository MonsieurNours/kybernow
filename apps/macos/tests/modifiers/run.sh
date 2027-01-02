#!/bin/bash
# Essai des modificateurs et des clics de la vue de session (KyberKit,
# StreamView.swift) : de vrais événements AppKit, ce qui part dans l'ordre.
# Rien ne s'affiche ; ni KyberKit ni les bibliothèques de Kyber à construire.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
KIT="$HERE/../../KyberKit"
# Deux fils qui touchent la même chose sans accord : l'essai échoue.
xcrun swiftc -sanitize=thread -Onone -swift-version 5 -module-name KyberKit -suppress-warnings -I "$HERE" -o "$WORK/modifiers" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$KIT/StreamView.swift" "$KIT/KeymapMac.swift"
TSAN_OPTIONS="halt_on_error=1" "$WORK/modifiers"
