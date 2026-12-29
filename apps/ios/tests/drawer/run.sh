#!/bin/bash
# Le tiroir de la session : jamais un mot coupé. Tous ses états, en français et
# en anglais, à trois tailles de texte, debout et couché, par la vitrine.
#
#   run.sh <KyberNow.app (Debug, simulateur)> <simulateur iPhone>
#
# Seul un nom d'ordinateur peut finir par « … », seul ou après « Invité sur ».
set -euo pipefail
APP="$1" SIM="$2" ID=fr.leslignesclaires.kybernow
ROOT="$(cd "$(dirname "$0")/../../../.." && pwd)"; T="$(mktemp -d)"
trap 'xcrun simctl ui "$SIM" content_size large 2>/dev/null || true; xcrun simctl terminate "$SIM" $ID >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
xcrun simctl install "$SIM" "$APP"
IMAGES="$(cd "$ROOT/tests/maquettes" && node -e "import('./moteur/vitrine.mjs').then(m=>console.log(m.IMAGES))")"
bad=0 n=0
# Ouvre l'écran en cours et range dans $1 ses textes coupés, triés ; un nom d'ordinateur peut l'être.
mesure() {
    n=$((n + 1)); local pret="$T/pret-$n"
    SIMCTL_CHILD_KYBERNOW_VITRINE="session.$sens.$etat" SIMCTL_CHILD_KYBERNOW_VITRINE_LANGUE=$langue SIMCTL_CHILD_KYBERNOW_VITRINE_THEME=sombre \
        SIMCTL_CHILD_KYBERNOW_VITRINE_PRET="$pret" SIMCTL_CHILD_KYBERNOW_VITRINE_DONNEES="$ROOT/tests/maquettes/vitrine/donnees.json" SIMCTL_CHILD_KYBERNOW_VITRINE_IMAGES="$IMAGES" \
        xcrun simctl launch --terminate-running-process "$SIM" $ID -AppleLanguages "($langue)" >/dev/null
    node -e "const fs=require('fs');const f=process.argv[1],fin=Date.now()+15000;const t=setInterval(()=>{if(fs.existsSync(f)||Date.now()>fin){clearInterval(t)}},50)" "$pret"
    [ -f "$pret" ] || return 1
    { cat "$pret"; echo; } | awk -F'\t' '$1 == "coupe" && $2 !~ /^(Invité sur |Guest on )?(PC du bureau|Office PC|Desk PC|Study PC)$/ { print $2 }' | LC_ALL=C sort -u > "$1"
}
for taille in large extra-extra-extra-large accessibility-extra-extra-extra-large; do
    xcrun simctl ui "$SIM" content_size $taille
    for langue in fr en; do for sens in debout telephone; do
        for etat in ouvert etat.faible.ouvert etat.relais.ouvert etat.enregistrement.ouvert etat.invite.ouvert etat.ami.ouvert; do
            # Un texte vraiment coupé l'est à chaque fois ; pendant que l'écran se couche,
            # une mesure peut tomber sur une largeur de passage. On en refait donc une.
            mesure "$T/un" || { echo "ÉCHEC : session.$sens.$etat ($langue, $taille) ne s'affiche pas"; bad=1; continue; }
            [ -s "$T/un" ] || continue
            mesure "$T/deux" || { echo "ÉCHEC : session.$sens.$etat ($langue, $taille) ne s'affiche pas"; bad=1; continue; }
            while IFS= read -r texte; do
                echo "ÉCHEC : « $texte » est coupé (session.$sens.$etat, $langue, $taille)"; bad=1
            done < <(LC_ALL=C comm -12 "$T/un" "$T/deux")
        done
    done; done
done
[ $bad = 0 ] && echo "drawer : $n mesures, aucun mot coupé"
exit $bad
