#!/bin/bash
# Essaie l'icône du Mac sans la Station : une app à part (identifiant
# « …station.essai »), compilée avec ESSAI, qui ne lit ni ne touche les
# services, les données et les autorisations de la vraie Station. Elle parle à
# un Admin d'essai (server/tray/view/vitrine/faux-admin.mjs).
#
#   essai.sh <dossier>            construit l'app dans <dossier>
#   KYBERNOW_STATION_DIR=<dossier de l'Admin d'essai> KYBERNOW_ESSAI_PAGE=home \
#       "<dossier>/KyberNow Station (essai).app/Contents/MacOS/essai"
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
EXE="$("$HERE/build.sh" --essai | tail -1)"
APP="$1/KyberNow Station (essai).app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$EXE" "$APP/Contents/MacOS/essai"
"$HERE/build.sh" --resources "$APP/Contents/Resources"
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>fr.leslignesclaires.kybernow.station.essai</string>
<key>CFBundleName</key><string>KyberNow Station (essai)</string>
<key>CFBundleExecutable</key><string>essai</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>LSUIElement</key><true/>
<key>LSMinimumSystemVersion</key><string>15.0</string>
</dict></plist>
EOF
codesign -f -s - "$APP" 2>/dev/null
echo "$APP"
