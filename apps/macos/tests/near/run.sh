#!/bin/bash
# Essai de l'écran de plus (KyberKit/NearCore.swift, commun au Mac, à l'iPhone, à l'iPad et à l'Apple TV) :
# l'attente, annulée, refusée, acceptée en retard, et les accords, face à une fausse Station.
# Rien ne s'affiche, rien ne sort sur le réseau, rien à construire avant.
#   run.sh [un autre NearCore.swift]
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -module-name KyberKit -suppress-warnings -I "$HERE" -o "$WORK/near" \
    "$HERE/main.swift" "$HERE/stubs.swift" "${1:-$HERE/../../KyberKit/NearCore.swift}"
"$WORK/near"
