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
ROOT="$(cd "$MAC/../.." && pwd)"
V3="$ROOT/brand/v3/produits"
# Les mêmes sources que l'app (project.yml) : la 0.90 en a dans quatre dossiers.
cp "$MAC"/KyberNow/*.swift "$MAC"/KyberNow/Cristal/*.swift "$MAC"/../apple/Cristal/*.swift "$MAC"/../apple/Block/*.swift \
    "$V3/swift/KyberNowTokens.swift" "$V3/swift/BlockProgram.swift" "$WORK/src/"
# Le point d'entrée de l'app laisse sa place à celui de l'essai.
sed -i '' 's/^@main$//' "$WORK/src/KyberNowApp.swift"
cp "${KYBERNOW_BAR_MAIN:-$HERE/main.swift}" "$WORK/src/main.swift"
xcrun xcstringstool compile "$MAC/KyberNow/Localizable.xcstrings" --output-directory "$APP/Resources"
cp -R "$MAC/KyberNow/Fonts/." "$APP/Resources/"
# Un autre essai peut demander le vrai bloc de cristal (tests/peinture) : ses images, sinon il ne se dessine pas.
[ -z "${KYBERNOW_BAR_BLOCK:-}" ] || cp "$V3"/plongee/images/*.webp "$V3"/plongee/textures/960/*.webp "$APP/Resources/"
cp "$ROOT"/apps/core/src/i18n/ecrans/{link,session,settings,games,system}.*.json "$APP/Resources/"
# Les icônes (Phosphor) du catalogue de l'app, pour les images de KYBERNOW_BAR_SNAPSHOTS.
xcrun actool "$MAC/KyberNow/Assets.xcassets" --compile "$APP/Resources" --platform macosx \
    --minimum-deployment-target 14.0 --output-partial-info-plist "$WORK/assets.plist" > /dev/null
# Identifiant à part : ni les préférences ni le Trousseau de l'app.
cat > "$APP/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>fr.leslignesclaires.kybernow.barre.essai</string>
<key>CFBundleExecutable</key><string>Essai</string><key>CFBundlePackageType</key><string>APPL</string>
<key>LSBackgroundOnly</key><true/><key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleLocalizations</key><array><string>fr</string><string>en</string></array>
</dict></plist>
P
VENDOR="$MAC/Vendor"
if ! xcrun swiftc ${KYBERNOW_BAR_SPEED:--Onone} -D DEBUG -swift-version 5 -target arm64-apple-macos15 -module-name KyberNow -suppress-warnings \
    -F "$PRODUCTS" -framework KyberKit -framework Sparkle -I "$VENDOR/include" -I "$VENDOR/KyberNow/include" -I "$MAC/PyroWave/module" -I "$MAC/../block/include" \
    -L "$VENDOR/Frameworks" -lkybernow -Xlinker -rpath -Xlinker "$PRODUCTS" -Xlinker -rpath -Xlinker "$VENDOR/Frameworks" \
    -o "$APP/MacOS/Essai" "$WORK"/src/*.swift > "$WORK/log" 2>&1; then
    grep "swift:.*error:" "$WORK/log" >&2 || grep error "$WORK/log" >&2 || cat "$WORK/log" >&2
    cp "$WORK/log" "${KYBERNOW_BAR_LOG:-/dev/null}" 2>/dev/null || true
    echo "Compilation de l'essai ratée." >&2
    exit 1
fi
for l in $(echo ${KYBERNOW_BAR_LANGS:-fr:fr_FR en:en_US}); do
    echo "== ${l%%:*}"
    "$APP/MacOS/Essai" -demo YES -hdrScreen YES -AppleLanguages "(${l%%:*})" -AppleLocale "${l##*:}"
done
