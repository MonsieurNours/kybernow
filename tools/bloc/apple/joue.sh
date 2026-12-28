#!/bin/bash
# Lance l'écran d'essai du Mac et rend ses lignes, jusqu'à « fin ».
#
#   tools/bloc/apple/joue.sh <EssaiMac.app> --mesure | --essais | --latence [--plein]
#
# Par `open` : lancée en direct après un arrêt forcé, l'app reste sans fenêtre.
set -euo pipefail
A="$1"; shift; S="$(mktemp)"
rm -rf "$HOME/Library/Saved Application State/fr.leslignesclaires.essai.EssaiMac.savedState"
open -n "$A" --stdout "$S" --stderr "$S" --args "$@"
for _ in $(seq 120); do sleep 0.5; grep -q " fin$" "$S" && break; done
grep -E "^(MESURE|ESSAI|LATENCE)|bloc :" "$S" || true
grep -q " fin$" "$S" || { pkill -f "EssaiMac.app/Contents/MacOS/EssaiMac" || true; echo "pas allé au bout" >&2; exit 1; }
! grep -q ECHEC "$S"
