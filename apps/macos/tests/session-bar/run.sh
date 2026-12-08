#!/bin/bash
# Essai hors écran de la barre de session : les vues de l'app compilées avec
# tests/session-bar/main.swift, sans lancer l'app ni rien ouvrir à l'écran.
#
#     apps/macos/tests/session-bar/run.sh [dossier des produits Debug]
#
# Par défaut les produits de apps/macos/build ; il faut une construction Debug
# (KyberKit et Sparkle) : xcodebuild -scheme KyberNow -derivedDataPath build build
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
MAC="$(cd "$HERE/../.." && pwd)"
PRODUCTS="${1:-$MAC/build/Build/Products/Debug}"
[ -d "$PRODUCTS/KyberKit.framework" ] || { echo "Pas de construction Debug dans $PRODUCTS." >&2; exit 1; }
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/Essai.app/Contents"
mkdir -p "$APP/MacOS" "$APP/Resources" "$WORK/src"
cp "$MAC"/KyberNow/*.swift "$WORK/src/"
# Le point d'entrée de l'app laisse sa place à celui de l'essai.
sed -i '' 's/^@main$//' "$WORK/src/KyberNowApp.swift"
cp "$HERE/main.swift" "$WORK/src/main.swift"
xcrun xcstringstool compile "$MAC/KyberNow/Localizable.xcstrings" --output-directory "$APP/Resources"
cp -R "$MAC/KyberNow/Fonts/." "$APP/Resources/"
# Les icônes (Phosphor) du catalogue de l'app, pour les images de KYBERNOW_BAR_SNAPSHOTS.
xcrun actool "$MAC/KyberNow/Assets.xcassets" --compile "$APP/Resources" --platform macosx \
    --minimum-deployment-target 14.0 --output-partial-info-plist "$WORK/assets.plist" > /dev/null
# Identifiant à part : ni les préférences ni le Trousseau de l'app.
cat > "$APP/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>fr.leslignesclaires.kybernow.essai-barre</string>
<key>CFBundleExecutable</key><string>Essai</string><key>CFBundlePackageType</key><string>APPL</string>
<key>LSBackgroundOnly</key><true/><key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>fr</string><string>en</string></array>
</dict></plist>
P
VENDOR="$MAC/Vendor"
if ! xcrun swiftc -Onone -D DEBUG -swift-version 5 -target arm64-apple-macos15 -module-name KyberNow -suppress-warnings \
    -F "$PRODUCTS" -framework KyberKit -framework Sparkle -I "$VENDOR/include" -I "$VENDOR/KyberNow/include" -I "$MAC/PyroWave/module" \
    -L "$VENDOR/Frameworks" -lkybernow -Xlinker -rpath -Xlinker "$PRODUCTS" -Xlinker -rpath -Xlinker "$VENDOR/Frameworks" \
    -o "$APP/MacOS/Essai" "$WORK"/src/*.swift > "$WORK/log" 2>&1; then
    grep error "$WORK/log" >&2 || cat "$WORK/log" >&2
    echo "Compilation de l'essai ratée." >&2
    exit 1
fi
for l in fr:fr_FR en:en_US; do
    echo "== ${l%%:*}"
    "$APP/MacOS/Essai" -demo YES -hdrScreen YES -AppleLanguages "(${l%%:*})" -AppleLocale "${l##*:}"
done
