#!/bin/bash
# Petits écrans et grands textes : aucun mot coupé, chaque bouton entier, assez
# grand et seul à sa place, ou atteint en faisant défiler. Accueil, connexion,
# échecs, premiers pas et prêt, sur 320 et 375 points de large, à toutes les
# tailles de texte d'accessibilité, en français et en anglais, par la vitrine.
#
#   run.sh <KyberNow.app (Debug, simulateur)> <simulateur iPhone> [dossier des photos]
#   PLACES="744x1133 1133x744" run.sh <KyberNow.app> <simulateur iPad>      l'iPad mini
#
# Un simulateur suffit : la vitrine tient dans un coin de son écran (KYBERNOW_VITRINE_PLACE).
set -euo pipefail
APP="$1" SIM="$2" PHOTOS="${3:-}" ID=fr.leslignesclaires.kybernow
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"; T="$(mktemp -d)"
trap 'xcrun simctl ui "$SIM" content_size large 2>/dev/null || true; xcrun simctl terminate "$SIM" $ID >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
xcrun simctl install "$SIM" "$APP"
IMAGES="$(cd "$ROOT/tests/maquettes" && node -e "import('./moteur/vitrine.mjs').then(m=>console.log(m.IMAGES))")"
[ -z "$PHOTOS" ] || mkdir -p "$PHOTOS"
bad=0
for place in ${PLACES:-320x568 375x667}; do for langue in ${LANGUES:-fr en}; do for taille in ${TAILLES:-large extra-extra-extra-large accessibility-medium accessibility-large accessibility-extra-large accessibility-extra-extra-large accessibility-extra-extra-extra-large}; do
    xcrun simctl ui "$SIM" content_size "$taille"
    rm -f "$T/suite.json"; echo '{}' > "$T/suite.json"
    SIMCTL_CHILD_KYBERNOW_VITRINE_SUITE="$T/suite.json" SIMCTL_CHILD_KYBERNOW_VITRINE_PLACE="$place" SIMCTL_CHILD_KYBERNOW_VITRINE_BOUTONS=1 SIMCTL_CHILD_KYBERNOW_VITRINE_LANGUE="$langue" SIMCTL_CHILD_KYBERNOW_VITRINE_THEME=sombre \
        SIMCTL_CHILD_KYBERNOW_VITRINE_DONNEES="$ROOT/tests/maquettes/vitrine/donnees.json" SIMCTL_CHILD_KYBERNOW_VITRINE_IMAGES="$IMAGES" \
        xcrun simctl launch --terminate-running-process "$SIM" $ID -AppleLanguages "($langue)" >/dev/null
    node "$ROOT/apps/ios/tests/text-sizes/suite.mjs" "$T" "$SIM" "$place $langue $taille" "$PHOTOS" || bad=1
done; done; done
[ $bad = 0 ] && echo "text-sizes : tout est bon"
exit $bad
