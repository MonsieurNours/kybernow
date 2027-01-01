#!/bin/bash
# Étape 1 de l'essai d'écran : une fausse vidéo sur l'écran à cadence variable, 8 s puis 20 s.
# Le double clic vaut accord. Posé à côté de l'app d'essai par apps/macos/scripts/essai.sh.
cd "$(dirname "$0")" || exit 1
clear
echo "Une image colorée va couvrir l'écran central, 8 secondes puis 20 secondes."
echo "Ne touchez à rien. Cette fenêtre dira le résultat."; echo
R=resultat.txt; : > "$R"; NORMAL=""
arret() { rm -f sortie.txt; echo; echo "Arrêté ici : $1" | tee -a "$R"; echo "Ne lancez pas la suite, et dites-le."; exit 1; }
for essai in "temoin 8" "transparente 20"; do
    set -- $essai
    echo "== $1, $(date '+%d/%m %H:%M:%S')" | tee -a "$R"
    ./outils/surimpression --mode "$1" --ecran variable --accord --secondes "$2" --images 60 --normal "$NORMAL" > sortie.txt 2>&1; code=$?
    tee -a "$R" < sortie.txt
    [ "$code" = 0 ] || arret "code $code."
    if [ "$1" = temoin ]; then
        NORMAL="$(sed -n 's/^NORMAL=//p' sortie.txt)"
        # La vidéo seule, synchronisée, ne doit pas dérégler l'écran : `temoin` compte sans s'arrêter.
        case "$NORMAL" in *"Invalid actual_host_time"*) arret "la vidéo seule dérègle déjà l'écran." ;; esac
    fi
done
rm -f sortie.txt
echo "Terminé sans signe, $(date '+%H:%M:%S')" >> "$R"
echo; echo "Terminé sans signe. Vous pouvez passer à l'étape 2."
