#!/bin/bash
# L'image disque de KyberNow Link pour Mac : l'app, le dossier Applications, et le
# trait à 45° entre les deux. Le zip reste celui des mises à jour (Sparkle).
#
#     apps/macos/scripts/image-disque.sh <KyberNow Link.app> <sortie.dmg>
#
# L'app est déjà signée et notarisée. KYBERNOW_DMG_SIGNER=1 signe l'image (certificat
# de scripts/identite.sh) ; KYBERNOW_DMG_NOTARISER=1 l'envoie aussi à Apple (profil
# `kybernow`). Sans eux, une image d'essai. Rien n'est publié.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="${1:?app manquante}"
OUT="${2:?sortie manquante}"
NAME="$(basename "$APP")"
WORK="$(mktemp -d)"
MOUNT="$WORK/volume"
MOUNTED=0
cleanup() { [ "$MOUNTED" = 0 ] || hdiutil detach -quiet "$MOUNT" || hdiutil detach -quiet -force "$MOUNT" || true; rm -rf "$WORK"; }
trap cleanup EXIT

mkdir -p "$MOUNT" "$(dirname "$OUT")"
hdiutil create -quiet -volname "KyberNow Link" -fs HFS+ -size "$(($(du -sm "$APP" | cut -f1) + 40))m" "$WORK/image.dmg"
# `-nobrowse` : ni fenêtre du Finder, ni icône sur le bureau.
hdiutil attach -quiet -nobrowse -noautoopen -mountpoint "$MOUNT" "$WORK/image.dmg"
MOUNTED=1
ditto "$APP" "$MOUNT/$NAME"
ln -s /Applications "$MOUNT/Applications"
xcrun swift "$HERE/image-disque.swift" "$MOUNT" "$NAME"
# L'app est intacte : rien d'ajouté à sa signature.
codesign --verify --deep --strict "$MOUNT/$NAME"
rm -rf "$MOUNT/.fseventsd" "$MOUNT/.Trashes"
hdiutil detach -quiet "$MOUNT" || { sleep 3; hdiutil detach -quiet -force "$MOUNT"; }
MOUNTED=0
rm -f "$OUT"
hdiutil convert -quiet "$WORK/image.dmg" -format ULFO -o "$OUT"

if [ "${KYBERNOW_DMG_SIGNER:-0}" = 1 ]; then
    # shellcheck source=../../../scripts/identite.sh
    . "$HERE/../../../scripts/identite.sh"
    codesign -f -s "$KYBER_SIGN_IDENTITY" --timestamp "$OUT"
    codesign --verify --strict "$OUT"
fi
if [ "${KYBERNOW_DMG_NOTARISER:-0}" = 1 ]; then
    xcrun notarytool submit "$OUT" --keychain-profile kybernow --wait --timeout 30m
    xcrun stapler staple "$OUT"
    spctl --assess --type open --context context:primary-signature -vv "$OUT"
fi
echo "$OUT"
