#!/bin/bash
# Les commandes retenues de la vue de session de l'iPhone et de l'iPad
# (KyberKitIOS/StreamView.swift). UIKit tourne sur le Mac (Catalyst) : ni
# simulateur, ni fenêtre, ni bibliothèque de Kyber à construire.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$HERE/../../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
SDK="$(xcrun --sdk macosx --show-sdk-path)"
# Ce que la vue prend à kynput : le même remplaçant que l'essai du Mac.
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-ios18.0-macabi" -sdk "$SDK" \
    -Fsystem "$SDK/System/iOSSupport/System/Library/Frameworks" -L "$SDK/System/iOSSupport/usr/lib" \
    -module-name KyberKit -suppress-warnings -I "$APPS/macos/tests/modifiers" -o "$WORK/held" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APPS/ios/KyberKitIOS/StreamView.swift" "$APPS/ios/KyberKitIOS/TouchRules.swift"
"$WORK/held"
