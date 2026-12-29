#!/bin/bash
# Essai du prêt de l'ordinateur (KyberNow/Borrowed.swift, Lend.swift, Cristal/PretRegles.swift,
# InactifRegles.swift) face à des Stations simulées : empreinte et mot de passe de l'ami,
# réponse de l'hôte, fin d'un prêt, avis d'inactivité.
# Rien ne s'affiche, rien ne sort sur le réseau, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../../KyberNow"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
python3 "$HERE/ecrans.py" "$APP"
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -module-name KyberKit -suppress-warnings -o "$WORK/lend" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APP/Borrowed.swift" "$APP/Lend.swift" "$APP/Cristal/PretRegles.swift" "$APP/Cristal/InactifRegles.swift" "$APP/Cristal/ParcoursRegles.swift"
"$WORK/lend"
