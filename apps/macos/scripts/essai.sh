#!/bin/bash
# L'app d'essai : KyberNow Link pour Mac sous un autre nom et un autre
# identifiant, à côté de l'app de tous les jours. Ses préférences, son
# trousseau et son dossier sont à elle (KyberKit/AppSpace.swift) ; ni iCloud,
# ni mises à jour, ni lien kybernow://.
#
#     apps/macos/scripts/essai.sh [nom affiché]        → dist/<nom>.app et .zip
#
# KYBERNOW_ESSAI_SIGN choisit l'identité (« Developer ID Application… » par
# défaut). Rien n'est notarisé ni publié.
set -euo pipefail
MAC="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$MAC/../.." && pwd)"
NAME="${1:-KyberNow 0.90 essai}"
ID="fr.leslignesclaires.kybernow.essai"
SIGN="${KYBERNOW_ESSAI_SIGN:-Developer ID Application}"
DD="$MAC/build/essai"
LOG="$DD/essai.log"
mkdir -p "$DD" "$ROOT/dist"
cd "$MAC"
xcodegen generate -q
if ! xcodebuild -project KyberNow.xcodeproj -scheme KyberNow -configuration Release -derivedDataPath "$DD" \
    -destination 'platform=macOS,arch=arm64' ARCHS=arm64 ONLY_ACTIVE_ARCH=YES COMPILER_INDEX_STORE_ENABLE=NO \
    KN_APP_ID="$ID" KN_APP_NAME="$NAME" KN_URL_SCHEME=kybernow-essai \
    CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=- PROVISIONING_PROFILE_SPECIFIER= CODE_SIGN_ENTITLEMENTS= build > "$LOG" 2>&1; then
    grep -E "error:" "$LOG" | sort -u >&2 || tail -20 "$LOG" >&2
    exit 1
fi
APP="$ROOT/dist/$NAME.app"
rm -rf "$APP"
ditto "$DD/Build/Products/Release/$NAME.app" "$APP"

# Le nom sous l'icône et dans la barre des menus vient des textes traduits.
for f in "$APP"/Contents/Resources/*.lproj/InfoPlist.strings; do
    for k in CFBundleName CFBundleDisplayName; do /usr/libexec/PlistBuddy -c "Set :$k $NAME" "$f" 2>/dev/null || true; done
done
/usr/libexec/PlistBuddy -c "Set :CFBundleName $NAME" "$APP/Contents/Info.plist"

# Micro et caméra seulement : pas d'iCloud, pas de trousseau partagé.
RIGHTS="$DD/essai.entitlements"
cat > "$RIGHTS" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>com.apple.security.device.audio-input</key><true/>
<key>com.apple.security.device.camera</key><true/>
</dict></plist>
P
# Du plus profond au paquet : bibliothèques, aides, cadres, app.
find "$APP/Contents" \( -name "*.dylib" -o -name "*.xpc" -o -name "*.framework" -o -name "*.app" -o -name "Autoupdate" \) -print |
    awk '{ print length, $0 }' | sort -rn | cut -d' ' -f2- | while IFS= read -r item; do
    codesign --force --options runtime --timestamp=none --preserve-metadata=entitlements -s "$SIGN" "$item"
done
codesign --force --options runtime --timestamp=none --entitlements "$RIGHTS" -s "$SIGN" "$APP"
codesign --verify --deep --strict "$APP"
[ -z "$(find "$APP" -iname '*vitrine*')" ] || { echo "La vitrine est dans l'app." >&2; exit 1; }
rm -f "$ROOT/dist/$NAME.zip"
ditto -c -k --keepParent "$APP" "$ROOT/dist/$NAME.zip"
echo "$APP"
