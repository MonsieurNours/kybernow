#!/bin/bash
# Essai des règles de « Manette vue par les jeux » propres au Mac ; les communes : apps/ios/tests/pad-view.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -suppress-warnings -o "$WORK/essai" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/ManetteRegles.swift" "$HERE/../../KyberNow/Cristal/ManettePaires.swift"
"$WORK/essai"
