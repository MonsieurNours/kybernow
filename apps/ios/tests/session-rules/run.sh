#!/bin/bash
# Règles de session sans interface (iPhone, iPad, Apple TV), sans simulateur :
# veille retenue, perte du premier plan, menu pendant la reconnexion.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../.."
WORK="$(mktemp -d)"
# La raison donnée par le cœur ne se perd pas entre le moteur et la page.
grep -q "over(reason: engine?.endingError)" "$APP/../tvos/KyberNowTV/SessionModel.swift" || { echo "ÉCHEC : la raison d'une fin n'est plus lue"; exit 1; }
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/session-rules" "$HERE/main.swift" "$APP/KyberNowIOS/SessionRules.swift"
"$WORK/session-rules"
