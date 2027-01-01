#!/bin/bash
# Signature finale de la version diffusée, après xcodebuild (Release) :
#   apps/macos/scripts/sign-release.sh apps/macos/build/Build/Products/Release/"KyberNow Link.app"
#
# Xcode copie Sparkle (paquet Swift) dans l'app après les phases du projet,
# avec la signature de Sparkle : la notarisation exige notre Developer ID, le
# runtime renforcé et un horodatage sur chacun de ses outils. On les
# re-signe du plus profond au framework (ordre de la doc de Sparkle), puis
# l'app elle-même, dont le sceau doit couvrir ces nouvelles signatures.
#
# L'app garde les droits que lui a donnés Xcode : avec le profil Developer ID
# (iCloud), Xcode y ajoute l'identifiant d'app et l'équipe, que le fichier
# .entitlements ne contient pas ; le profil reste dans Contents/.
#
# Certificat : scripts/identite.sh (KYBER_SIGN_IDENTITY pour un autre).
set -euo pipefail
APP="${1:?usage : sign-release.sh "KyberNow Link.app"}"
# shellcheck source=../../../scripts/identite.sh
. "$(cd "$(dirname "$0")/../../.." && pwd)/scripts/identite.sh"
IDENTITY="$KYBER_SIGN_IDENTITY"
FLAGS=(--force --sign "$IDENTITY" --options runtime --timestamp)
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ENTITLEMENTS="$WORK/KyberNow.entitlements"
codesign -d --entitlements "$ENTITLEMENTS" --xml "$APP" 2>/dev/null

# Plus de chemin de ce poste, puis KyberKit signé de nouveau. Les symboles restent ici, jamais publiés.
HERE="$(cd "$(dirname "$0")" && pwd)"
VERSION="$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$APP/Contents/Info.plist")"
"$HERE/neutre-app.sh" "$APP" "$HERE/../build/symboles/$VERSION"
codesign "${FLAGS[@]}" "$APP/Contents/Frameworks/KyberKit.framework"

SPARKLE="$APP/Contents/Frameworks/Sparkle.framework/Versions/B"
codesign "${FLAGS[@]}" "$SPARKLE/XPCServices/Installer.xpc"
codesign "${FLAGS[@]}" --preserve-metadata=entitlements "$SPARKLE/XPCServices/Downloader.xpc"
codesign "${FLAGS[@]}" "$SPARKLE/Autoupdate"
codesign "${FLAGS[@]}" "$SPARKLE/Updater.app"
codesign "${FLAGS[@]}" "$APP/Contents/Frameworks/Sparkle.framework"
codesign "${FLAGS[@]}" --entitlements "$ENTITLEMENTS" "$APP"
codesign -v --deep --strict "$APP"
"$HERE/../../../scripts/dependances-mac.sh" "$APP"
echo "Signée : $IDENTITY"
