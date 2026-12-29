#!/bin/bash
# Les modes l'un après l'autre sur un écran, arrêt au premier signe.
#   suite.sh <écran> --accord            les trois moins risqués : la vidéo seule, le nouveau chemin, avec la vue transparente
#   suite.sh <écran> --accord-second     les façons du 29/12, qui ont pu bloquer l'écran : un accord à part
# KN_HUD=1 : macOS écrit sur l'image si elle est directe ou composée.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
case "${2:-}" in
    --accord) MODES="temoin integree transparente" ;;
    --accord-second) MODES="temoin unie encre encre-animee metal metal-synchro verre verre-anime" ;;
    *) echo "suite.sh <écran> --accord | --accord-second : une fenêtre couvre l'écran, seulement avec l'accord de son utilisateur." >&2; exit 2 ;;
esac
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -O -suppress-warnings -swift-version 5 -target "$(uname -m)-apple-macos14.0" -o "$WORK/surimpression" "$HERE/main.swift"
[ "${KN_HUD:-0}" = 1 ] && export MTL_HUD_ENABLED=1
NORMAL=""
for mode in $MODES; do
    echo "== $mode, $(date +%H:%M:%S)"
    if ! "$WORK/surimpression" --mode "$mode" --ecran "$1" --accord --secondes 8 --normal "$NORMAL" > "$WORK/sortie"; then
        cat "$WORK/sortie"; echo "Arrêté à « $mode » : la suite n'est pas jouée."; exit 1
    fi
    cat "$WORK/sortie"
    # Ce que la vidéo seule produit déjà n'est pas un signe pour les suivants.
    [ "$mode" = temoin ] && NORMAL="$(sed -n 's/^NORMAL=//p' "$WORK/sortie")"
done
echo "Aucun signe de plus que la vidéo seule."
