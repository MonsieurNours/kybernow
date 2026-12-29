#!/bin/bash
# Les modes l'un après l'autre sur un écran, arrêt au premier signe.
#   suite.sh <écran> --accord            les trois moins risqués : la vidéo seule, le nouveau chemin, avec la vue transparente
#   suite.sh <écran> --accord-second     les façons du 29/12, qui ont pu bloquer l'écran : un accord à part
# KN_HUD=1 : un second passage, après le premier sans signe, où macOS écrit sur l'image si elle est directe ou composée.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
case "${2:-}" in
    --accord) MODES="temoin temoin:160 integree transparente" ;;
    --accord-second) MODES="temoin unie encre encre-animee metal metal-synchro verre verre-anime" ;;
    *) echo "suite.sh <écran> --accord | --accord-second : une fenêtre couvre l'écran, seulement avec l'accord de son utilisateur." >&2; exit 2 ;;
esac
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -O -suppress-warnings -swift-version 5 -target "$(uname -m)-apple-macos14.0" -o "$WORK/surimpression" "$HERE/main.swift" "$HERE/../../KyberNow/Cristal/PaintVeil.swift"
play() {
    local normal="" mode seconds images
    for mode in $MODES; do
        # « temoin:160 » : la vidéo seule, à la cadence de l'écran ; sinon 60 images par seconde, comme une session.
        images=60; case "$mode" in *:*) images="${mode#*:}"; mode="${mode%%:*}" ;; esac
        # Les deux nouveaux dessins restent plus longtemps : un écran se dérègle parfois après coup.
        case "$mode" in integree | transparente) seconds=20 ;; *) seconds=8 ;; esac
        echo "== $mode à $images images par seconde, $(date +%H:%M:%S)$1"
        if ! "$WORK/surimpression" --mode "$mode" --ecran "$SCREEN" --accord --secondes "$seconds" --images "$images" --normal "$normal" > "$WORK/sortie"; then
            cat "$WORK/sortie"; echo "Arrêté à « $mode » : la suite n'est pas jouée."; exit 1
        fi
        cat "$WORK/sortie"
        # Ce que la vidéo seule produit déjà n'est pas un signe pour les suivants.
        [ "$mode" != temoin ] || normal="$normal,$(sed -n 's/^NORMAL=//p' "$WORK/sortie")"
    done
    echo "Aucun signe de plus que la vidéo seule. Comparer le nombre d'« Invalid actual_host_time » d'un mode à l'autre."
}
SCREEN="$1"
play ""
# Les chiffres de macOS se posent eux-mêmes sur l'image : jamais au premier passage, il doit rester pur.
if [ "${KN_HUD:-0}" = 1 ]; then
    export MTL_HUD_ENABLED=1
    play ", avec les chiffres de macOS"
fi
