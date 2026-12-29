#!/bin/bash
# Pose les icônes de KyberNow Link (l'app, et près de l'horloge) dans un thème
# d'icônes : icones.sh <dossier share/icons>. Celles de la Station, à côté dans
# la charte (brand/v3/produits/linux/icons), vont avec elle.
set -euo pipefail
FROM="$(cd "$(dirname "$0")/../../.." && pwd)/brand/v3/produits/linux/icons"
TO="$1"
cd "$FROM"
find hicolor -type f -name 'fr.leslignesclaires.kybernow*' ! -name '*.kybernow.station*' | while read -r f; do
    mkdir -p "$TO/$(dirname "$f")" && install -m644 "$f" "$TO/$f"
done
