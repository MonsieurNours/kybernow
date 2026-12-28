#!/bin/bash
# Une démonstration ne cherche jamais les vrais ordinateurs du réseau : la
# découverte des apps Mac, iPhone et Apple TV (Discovery.swift) reste éteinte.
# Rien n'est envoyé, rien ne s'affiche, rien à construire avant.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -D DEBUG -module-name KyberKit -suppress-warnings -o "$WORK/demo" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$HERE/../../KyberNow/Discovery.swift"
"$WORK/demo"
