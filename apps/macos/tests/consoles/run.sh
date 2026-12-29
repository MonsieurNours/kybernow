#!/bin/bash
# Essai des consoles PlayStation (KyberNow/PlayStation.swift) face à une console
# simulée : reprendre la partie, dernière image, fenêtre fermée pendant le réveil.
# Rien ne s'affiche, rien ne sort sur le réseau, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../../KyberNow"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# Le fichier de l'app importe KyberKit : ici, les doublures en tiennent lieu.
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -module-name KyberKit -suppress-warnings -o "$WORK/consoles" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APP/PlayStation.swift" "$APP/PlayStationSync.swift" "$APP/Cristal/ConsoleModele.swift"
"$WORK/consoles"
