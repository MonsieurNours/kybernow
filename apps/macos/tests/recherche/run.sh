#!/bin/bash
# Essai de la recherche (⌘K). Ses règles d'abord : rien à construire avant.
#
#     apps/macos/tests/recherche/run.sh [dossier des produits Debug]
#
# Avec une construction Debug, le vrai accueil aussi : ⌘K, les flèches, Entrée, Échap et le clic,
# jusqu'à l'action. Aucune fenêtre à l'écran, aucune session, aucune recherche sur le réseau.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -swift-version 5 -o "$WORK/regles" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/RechercheRegles.swift" "$HERE/../../KyberNow/Cristal/TitresRegles.swift"
"$WORK/regles"
[ -n "${1:-}" ] || exit 0
KYBERNOW_BAR_BLOCK=1 KYBERNOW_BAR_MAIN="$HERE/accueil.swift" bash "$HERE/../session-bar/run.sh" "$1"
