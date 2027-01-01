#!/bin/bash
# Le peintre des surfaces de session, sans l'app ni les bibliothèques de Kyber. Aucune fenêtre affichée.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$HERE/../../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
T="$(uname -m)-apple-macos14.0"
# Un KyberKit réduit à ce que le peintre demande, avec ses vraies feuilles.
xcrun swiftc -O -swift-version 5 -suppress-warnings -target "$T" -parse-as-library -module-name KyberKit -emit-module -emit-module-path "$WORK/KyberKit.swiftmodule" \
    -emit-library -static -o "$WORK/libKyberKit.a" "$HERE/kyberkit.swift" "$APPS/macos/KyberKit/Overlays.swift"
xcrun swiftc -O -swift-version 5 -suppress-warnings -target "$T" -module-name Peintre -I "$WORK" -L "$WORK" -lKyberKit -o "$WORK/peintre" \
    "$HERE/main.swift" "$APPS/macos/KyberNow/Cristal/SurfacesPeintes.swift" "$APPS/macos/KyberNow/Cristal/PaintVeil.swift" "$APPS/apple/Cristal/KNPalette.swift" "$APPS/../brand/v3/produits/swift/KyberNowTokens.swift"
"$WORK/peintre"
