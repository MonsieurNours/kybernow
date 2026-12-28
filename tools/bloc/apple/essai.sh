#!/bin/bash
# Construit l'écran d'essai du bloc. Rien n'est installé ni signé pour de vrai ;
# ni Vendor, ni les apps ne sont touchés.
#
#   tools/bloc/apple/essai.sh mac|ios|tvos [dossier]    rend le chemin de l'app
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
Q="${1:?mac, ios ou tvos}"; D="${2:-$(mktemp -d)}"; mkdir -p "$D/lib"
case "$Q" in
    mac)  C=(); N=mac; S=EssaiMac; DEST="platform=macOS,arch=arm64"; P=Release ;;
    ios)  C=(aarch64-apple-ios-sim); N=ios-sim; S=EssaiIOS; DEST="generic/platform=iOS Simulator"; P=Release-iphonesimulator ;;
    tvos) C=(aarch64-apple-tvos-sim); N=tvos-sim; S=EssaiTV; DEST="generic/platform=tvOS Simulator"; P=Release-appletvsimulator ;;
    *) echo "mac, ios ou tvos" >&2; exit 2 ;;
esac
../construit.sh "$D/lib/$N" ${C[@]+"${C[@]}"}
xcodegen generate --quiet --spec project.yml --project "$D" --project-root .
xcodebuild -quiet -project "$D/EssaiBloc.xcodeproj" -scheme "$S" -configuration Release -destination "$DEST" -derivedDataPath "$D/dd" BLOC_LIB="$D/lib" BLOC_RACINE="$(cd ../../.. && pwd)" build
echo "$D/dd/Build/Products/$P/$S.app"
