#!/bin/bash
# Étape 3 : la vidéo seule, non synchronisée, 5 s au plus, arrêt au premier signe. Le double clic vaut accord.
cd "$(dirname "$0")" || exit 1
clear
grep -q "^Terminé sans signe" resultat.txt 2>/dev/null || { echo "L'étape 1 n'est pas passée sans signe : ne lancez pas celle-ci."; exit 1; }
# Sans réponse en une minute, ou autre chose que oui : on ne fait rien.
read -r -t 60 -p "L'étape 2 s'est-elle bien passée ? (oui / non) " dit || dit=non
case "$dit" in [oO] | [oO][uU][iI]) ;; *) echo; echo "Rien n'est lancé."; exit 1 ;; esac
echo; echo "Une image colorée va couvrir l'écran central, 5 secondes au plus. Ne touchez à rien."; echo
echo "== temoin immédiat, $(date '+%d/%m %H:%M:%S')" >> resultat.txt
# Rien n'est normal ici, pas même ce qu'un passage précédent aurait montré.
./outils/surimpression --mode temoin --ecran variable --accord --immediat --secondes 5 --images 60 --normal "" 2>&1 | tee -a resultat.txt
echo; echo "Terminé. « ARRÊT » est ici une réponse utile, pas une panne."
