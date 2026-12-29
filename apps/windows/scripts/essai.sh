#!/bin/bash
# Version d'essai de KyberNow Link pour Windows : elle s'ouvre à côté de l'app installée (nom, dossiers, mots de
# passe et instance à elle, src/space.rs). Un zip par processeur : ouvrir « KyberNow Link essai.exe ».
#
#   apps/windows/scripts/essai.sh [x64|arm64]…     les deux sans argument, puis leur installateur
#                                                  commun, KyberNow-Link-essai-Setup.exe
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
SETUP=
[ $# -gt 0 ] || { SETUP=1; set -- x64 arm64; }
for arch in "$@"; do
    KYBERNOW_ESSAI=1 "$HERE/scripts/build.sh" --arch "$arch"
    name="KyberNow-Link-essai-$arch"
    rm -rf "$HERE/dist/$name" "$HERE/dist/$name.zip"
    mv "$HERE/dist/$arch" "$HERE/dist/$name"
    mv "$HERE/dist/$name/kybernow.exe" "$HERE/dist/$name/KyberNow Link essai.exe"
    # L'archive d'une version livrée n'a rien à faire à côté d'un essai.
    rm -f "$HERE"/dist/KyberNow-*-windows-"$arch".zip
    (cd "$HERE/dist" && zip -qr "$name.zip" "$name")
    echo "==> $HERE/dist/$name.zip"
done
[ -z "$SETUP" ] || KYBERNOW_ESSAI=1 "$HERE/scripts/build-installer.sh"
