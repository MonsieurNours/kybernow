#!/bin/bash
# Le moteur OpenGL contre les images de référence, hors écran : Mac (OpenGL 4.1)
# ou Linux (OpenGL ES 3 par EGL). Quelques secondes. Pillow et NumPy.
#
#   tools/bloc/gl.sh [dossier de travail]
#
# Seuils : les références du dépôt sont compressées, ce qui coûte à lui seul de
# 0,7 à 2,7 niveaux en moyenne (mesuré contre les mêmes sans perte) ; un moteur
# juste est à 0,0 des références exactes, 1,5 avec le processeur seul. 3,5 couvre
# les deux. Le long de la coupe, 34 au lieu de 26 pour la même raison (un bon rendu va jusqu'à 32,4 ; l'ancien, au filet
# gris, montait à 49,7) ; un décalage de forme se voit d'abord dans la pire zone (10).
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
D="${1:-$(mktemp -d)}"
tools/bloc/construit.sh "$D/lib"
echec=0
for r in brand/v3/produits/plongee/reference tools/bloc/references; do
    n="$D/$(basename "$r")"; mkdir -p "$n"
    python3 tools/bloc/prepare.py "$r" "$n"
    "$D/lib/cas" "$n" > "$n/cas.log" || { cat "$n/cas.log"; exit 1; }
    awk 'NR==1; NR>1{s+=$(NF-1); if ($(NF-1)>m) m=$(NF-1)} END{printf "un rendu : %.1f ms en moyenne, %.1f au plus\n", s/(NR-1), m}' "$n/cas.log"
    python3 tools/bloc/prepare.py --png "$n"
    python3 tools/bloc/compare.py "$r" "$n" --seuil 3.5 --coupe 34 --planche "$n/planche.png" || echec=1
done
exit "$echec"
