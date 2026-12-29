#!/bin/bash
# Les modes l'un après l'autre sur un écran, du plus sûr au moins sûr : arrêt au premier signe.
#   suite.sh <écran> --accord [mode…]
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
[ $# -ge 2 ] && [ "$2" = --accord ] || { echo "suite.sh <écran> --accord [mode…] : une fenêtre couvre l'écran, seulement avec l'accord de son utilisateur." >&2; exit 2; }
SCREEN="$1"; shift 2
[ $# -gt 0 ] || set -- temoin integree transparente unie encre encre-animee metal metal-synchro verre verre-anime
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -O -suppress-warnings -swift-version 5 -target "$(uname -m)-apple-macos14.0" -o "$WORK/surimpression" "$HERE/main.swift"
for mode in "$@"; do
    echo "== $mode, $(date +%H:%M:%S)"
    "$WORK/surimpression" --mode "$mode" --ecran "$SCREEN" --accord --secondes 8 || { echo "Arrêté à « $mode » : la suite n'est pas jouée."; exit 1; }
done
echo "Aucun signe sur $# modes."
