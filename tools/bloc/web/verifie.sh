#!/bin/bash
# Le moteur des pages contre les images de référence du dépôt (seuils : tools/bloc/gl.sh).
#
#   tools/bloc/web/verifie.sh <dossier> [option de Chrome…]
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.."
D="$1"; shift; echec=0
for r in brand/v3/produits/plongee/reference tools/bloc/references; do
    n="$D/$(basename "$r")"
    node tools/bloc/web/rendus.mjs "$n" "$r" "$@"
    python3 tools/bloc/compare.py "$r" "$n" --seuil 3.5 --coupe 34 || echec=1
done
exit "$echec"
