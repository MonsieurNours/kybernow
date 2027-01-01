#!/bin/bash
# Petits écrans et grands textes : aucun mot coupé, chaque bouton entier, assez
# grand et seul à sa place, ou atteint en faisant défiler. Accueil, connexion,
# échecs, premiers pas, prêt et tiroir de session, sur 320 et 375 points de large, à toutes les
# tailles de texte d'accessibilité, en français et en anglais, par la vitrine.
#
#   run.sh <KyberNow.app (Debug, simulateur)> <simulateur iPhone> [dossier des photos]
#   PLACES="744x1133 1133x744" run.sh <KyberNow.app> <simulateur iPad>      l'iPad mini
#
# Un simulateur suffit : la vitrine tient dans un coin de son écran (KYBERNOW_VITRINE_PLACE).
set -euo pipefail
APP="$1" SIM="$2" PHOTOS="${3:-}" ID=fr.leslignesclaires.kybernow
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"; T="$(mktemp -d)"
trap 'xcrun simctl terminate "$SIM" $ID >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
xcrun simctl install "$SIM" "$APP"
IMAGES="$(cd "$ROOT/tests/maquettes" && node -e "import('./moteur/vitrine.mjs').then(m=>console.log(m.IMAGES))")"
[ -z "$PHOTOS" ] || mkdir -p "$PHOTOS"
bad=0
for place in ${PLACES:-320x568 375x667}; do for langue in ${LANGUES:-fr en}; do for taille in ${TAILLES:-large xxxLarge accessibility1 accessibility2 accessibility3 accessibility4 accessibility5}; do
    # Un dossier par lancement : jamais la réponse du précédent. La taille du texte se donne à l'app, pas au simulateur.
    D="$T/$place-$langue-$taille"; mkdir "$D"; echo '{}' > "$D/suite.json"
    SIMCTL_CHILD_KYBERNOW_VITRINE_SUITE="$D/suite.json" SIMCTL_CHILD_KYBERNOW_VITRINE_PLACE="$place" SIMCTL_CHILD_KYBERNOW_VITRINE_ATTENTE="${ATTENTE:-250}" SIMCTL_CHILD_KYBERNOW_VITRINE_TEXTE="$taille" SIMCTL_CHILD_KYBERNOW_VITRINE_BOUTONS=1 SIMCTL_CHILD_KYBERNOW_VITRINE_LANGUE="$langue" SIMCTL_CHILD_KYBERNOW_VITRINE_THEME=sombre \
        SIMCTL_CHILD_KYBERNOW_VITRINE_DONNEES="$ROOT/tests/maquettes/vitrine/donnees.json" SIMCTL_CHILD_KYBERNOW_VITRINE_IMAGES="$IMAGES" \
        xcrun simctl launch --terminate-running-process "$SIM" $ID -AppleLanguages "($langue)" >/dev/null
    node "$ROOT/apps/ios/tests/text-sizes/suite.mjs" "$D" "$SIM" "$place $langue $taille" "$PHOTOS" || bad=1
done; done; done
[ $bad = 0 ] && echo "text-sizes : tout est bon"
exit $bad
