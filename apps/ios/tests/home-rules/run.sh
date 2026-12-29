#!/bin/bash
# Règles de l'accueil de l'iPhone et de l'iPad, sans simulateur : un essai par
# défaut trouvé à la relecture (PR 102).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/home-rules" "$HERE/main.swift" "$APP/KyberNowIOS/Cristal/HomeRules.swift"
"$WORK/home-rules"
# Ce que seul le code dit : l'accueil écoute ses ordinateurs, et retirer passe toujours par la question.
grep -q "store.objectWillChange.sink" "$APP/KyberNowIOS/AppModel.swift" || { echo "ÉCHEC : l'accueil ne suit plus l'état des ordinateurs"; exit 1; }
if grep -rn "removeBorrowed(" "$APP/KyberNowIOS" --include='*.swift' | grep -v "func removeBorrowed\|case let .borrowed(c): removeBorrowed"; then
    echo "ÉCHEC : un ordinateur d'ami est retiré sans question"; exit 1
fi
echo "home-rules : tout est bon"
