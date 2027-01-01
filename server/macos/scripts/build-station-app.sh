#!/bin/bash
# KyberNow Station pour Mac (jalon 6 de docs/station-macos.md) : l'app, son
# installateur, son désinstalleur et le .dmg, signés Developer ID.
#
#   build-station-app.sh             construit tout dans server/macos/dist/
#   build-station-app.sh --notarize  et fait notariser l'app puis le .dmg par
#                                    Apple (profil « kybernow » de notarytool,
#                                    docs/releases.md), tickets agrafés
#
# dist/
#   KyberNow Station.app            l'app installée dans Applications : icône de la
#                                   barre des menus (exécutable principal), Kyber,
#                                   Admin, agent des écrans, fenêtres (kybernow-ui),
#                                   agent de console du prêt (kybernow-console),
#                                   vérification PyroWave d'Admin (kybernow-pyrowave-check),
#                                   sortie son et moteur du client web en ressources
#   Install KyberNow Station.app    « Installer KyberNow Station » en français :
#                                   kybernow-ui, l'app ci-dessus en ressources
#   Uninstall KyberNow Station.app  « Désinstaller KyberNow Station » : kybernow-ui
#                                   en mode désinstallation (KyberNowMode)
#   KyberNow-Station-Mac.dmg        les deux dernières
#   KyberNow-Station-Mac-update.zip l'app seule, pour la mise à jour depuis Admin
#                                   (applicateur : server/admin/src/update/mac.rs)
#
# Prérequis : server/macos/scripts/build-kyber.sh (Kyber compilé), node et npm,
# Rust, Xcode (swiftc, clang), l'identité Developer ID dans le trousseau, et
# third_party/payload/kyber-0.30.0 et third_party/kyber-web-out dans le dépôt
# principal (moteur du client web, comme sous Windows).
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
# Chemin absolu : relatif, git le donne depuis $ROOT, pas depuis le dossier courant (STMAC-18).
MAIN="$(cd "$(git -C "$ROOT" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)"
# Équipe et certificat : scripts/identite.sh.
# shellcheck source=../../../scripts/identite.sh
. "$ROOT/scripts/identite.sh"
IDENTITY="$KYBER_SIGN_IDENTITY"
ENTITLEMENTS="$ROOT/server/macos/station.entitlements"
BUNDLE_ID="fr.leslignesclaires.kybernow.station"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/server/installer/Cargo.toml" | head -1)"
OUT="$ROOT/server/macos/dist"
WORK="$OUT/work"
NOTARIZE=0
[ "${1:-}" = "--notarize" ] && NOTARIZE=1

export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"
step() { printf '\n==> %s\n' "$*"; }

mkdir -p "$WORK"

# KYBER_FROM_APP=<app KyberNow Station déjà construite> : Kyber (exécutables,
# bibliothèques, réglages) repris de cette app, sans réempaqueter third_party
# (essais pendant qu'un autre travail y recompile Kyber).
if [ -n "${KYBER_FROM_APP:-}" ]; then
    step "Kyber repris de $KYBER_FROM_APP"
    KYAPP="$WORK/kyber-from-app.app"
    rm -rf "$KYAPP"
    mkdir -p "$KYAPP/Contents/MacOS" "$KYAPP/Contents/Resources"
    cp "$KYBER_FROM_APP"/Contents/MacOS/{kycontroller,kyavserver,kynputserver} "$KYAPP/Contents/MacOS/"
    # Vérification PyroWave d'Admin : de l'app donnée, sinon du rootfs.
    cp "$KYBER_FROM_APP/Contents/MacOS/kybernow-pyrowave-check" "$KYAPP/Contents/MacOS/" 2>/dev/null \
        || cp "$(cd "${KYBER_DIR:-$ROOT/third_party/kyber-desktop-macos}" && pwd -P)/rootfs-arm64-macos/bin/kybernow-pyrowave-check" "$KYAPP/Contents/MacOS/"
    cp -R "$KYBER_FROM_APP/Contents/Frameworks" "$KYAPP/Contents/Frameworks"
    cp "$KYBER_FROM_APP/Contents/Resources/kyber/kyber_config.toml" "$KYAPP/Contents/Resources/"
else
    step "Kyber (empaquetage et signature des bibliothèques)"
    "$HERE/run-kyber.sh" package >/dev/null
    KYAPP="$(cd "${KYBER_DIR:-$ROOT/third_party/kyber-desktop-macos}" && pwd -P)/KyberNow-Station-Kyber.app"
fi

step "Admin"
(cd "$ROOT/server/web" && npm ci --silent && npm run build --silent)
(cd "$ROOT/server/admin" && touch src/assets.rs && cargo build --release --quiet)

step "Agent des écrans, icône de la barre des menus, sortie son, manettes"
AGENT="$("$ROOT/server/macos/display-agent/build.sh" | tail -1)"
MENUBAR="$("$ROOT/server/macos/menubar/build.sh" | tail -1)"
DRIVER="$("$ROOT/server/macos/audio-driver/build.sh" | tail -1)"
# Manettes virtuelles : app d'aide à part, pour le profil d'Apple qui porte
# le droit HID Virtual Device (docs/station-macos.md, « Manettes »).
GAMEPADS="$("$ROOT/server/macos/gamepads/build.sh" "$VERSION" | tail -1)"

# Caméra de l'appareil (docs/webcam.md, « Station Mac ») : l'extension
# CoreMediaIO et l'outil que lance kycontroller, seulement avec un profil
# Developer ID de l'app ($KYBERNOW_STATION_PROFILE, sinon le premier valable
# des dossiers de Xcode) qui autorise « System Extension ». Sans lui, ni
# l'une ni l'autre : la caméra n'est pas proposée aux apps face à ce Mac.
camera_profile_ok() {
    local tmp pb=/usr/libexec/PlistBuddy ok=1
    tmp="$(mktemp -t kybernow-profile)"
    security cms -D -i "$1" > "$tmp" 2>/dev/null || { rm -f "$tmp"; return 1; }
    [ "$($pb -c 'Print :Entitlements:com.apple.application-identifier' "$tmp" 2>/dev/null)" = "$KYBER_TEAM_ID.$BUNDLE_ID" ] &&
        [ "$($pb -c 'Print :Entitlements:com.apple.developer.system-extension.install' "$tmp" 2>/dev/null)" = "true" ] &&
        [ "$($pb -c 'Print :ProvisionsAllDevices' "$tmp" 2>/dev/null)" = "true" ] &&
        [ "$(date -j -f '%a %b %d %T %Z %Y' "$($pb -c 'Print :ExpirationDate' "$tmp")" +%s 2>/dev/null || echo 0)" -gt "$(date +%s)" ] &&
        ok=0
    rm -f "$tmp"
    return $ok
}
CAMERA_PROFILE="${KYBERNOW_STATION_PROFILE:-}"
if [ -z "$CAMERA_PROFILE" ]; then
    for p in "$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"/*.provisionprofile \
             "$HOME/Library/MobileDevice/Provisioning Profiles"/*.provisionprofile; do
        [ -f "$p" ] && camera_profile_ok "$p" && { CAMERA_PROFILE="$p"; break; }
    done
elif ! camera_profile_ok "$CAMERA_PROFILE"; then
    echo "Profil $CAMERA_PROFILE refusé : il faut l'App ID $KYBER_TEAM_ID.$BUNDLE_ID, « System Extension » et un profil Developer ID valable" >&2
    exit 1
fi
CAMERA_EXT=""
# Jamais le kybernow-camera d'une construction d'avant : si clang échoue,
# l'outil manque et la construction s'arrête (TRANS-07).
rm -f "$WORK/kybernow-camera"
if [ -n "$CAMERA_PROFILE" ]; then
    CAMERA_EXT="$("$ROOT/server/macos/camera-extension/build.sh" "$VERSION" | tail -1)"
    "$ROOT/server/camera/build.sh" macos \
        "$(cd "${KYBER_DIR:-$ROOT/third_party/kyber-desktop-macos}" && pwd -P)/rootfs-arm64-macos" "$WORK/kybernow-camera" >/dev/null
    echo "    caméra : profil $(basename "$CAMERA_PROFILE"), extension et kybernow-camera dans l'app"
else
    echo "    caméra : aucun profil de l'app avec « System Extension » ; la caméra de l'appareil ne sera pas proposée"
fi

step "Agent de console du prêt (server/tray, docs/pret.md)"
(cd "$ROOT/server/tray" && cargo build --release --quiet)
CONSOLE="$ROOT/server/tray/target/release/kybernow-tray"

step "Fenêtres (installation, mise à jour, désinstallation, autorisations)"
(cd "$ROOT/server/installer/ui" && npm ci --silent && npm run build --silent)
(cd "$ROOT/server/installer" && cargo build --release --quiet --features ui --bin kybernow-ui)
UI="$ROOT/server/installer/target/release/kybernow-ui"

step "Icône de l'app"
ICNS="$ROOT/brand/v3/produits/icones-app/mac/station.icns"

# Info.plist d'un paquet : exécutable, identifiant, nom, puis lignes en plus.
info_plist() {
    local exe="$1" id="$2" name="$3" extra="${4:-}"
    cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>fr</string>
    <key>CFBundleExecutable</key><string>$exe</string>
    <key>CFBundleIdentifier</key><string>$id</string>
    <key>CFBundleName</key><string>$name</string>
    <key>CFBundleDisplayName</key><string>$name</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>Les Lignes Claires · AGPL-3.0</string>
$extra</dict>
</plist>
EOF
}

# Nom affiché dans la langue du Mac (InfoPlist.strings).
localized() {
    local bundle="$1" fr="$2" en="$3" more_fr="${4:-}" more_en="${5:-}"
    mkdir -p "$bundle/Contents/Resources/fr.lproj" "$bundle/Contents/Resources/en.lproj"
    printf '"CFBundleDisplayName" = "%s";\n"CFBundleName" = "%s";\n%s' "$fr" "$fr" "$more_fr" > "$bundle/Contents/Resources/fr.lproj/InfoPlist.strings"
    printf '"CFBundleDisplayName" = "%s";\n"CFBundleName" = "%s";\n%s' "$en" "$en" "$more_en" > "$bundle/Contents/Resources/en.lproj/InfoPlist.strings"
}

sign() {
    codesign -f -s "$IDENTITY" --timestamp -o runtime "$@"
}

step "KyberNow Station.app"
APP="$OUT/KyberNow Station.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources/kyber" "$APP/Contents/Resources/licenses"
cp "$MENUBAR" "$APP/Contents/MacOS/KyberNow Station"
# Le panneau de l'icône et ses images (server/tray/panel, brand/v3).
"$ROOT/server/macos/menubar/build.sh" --resources "$APP/Contents/Resources"
cp "$KYAPP"/Contents/MacOS/{kycontroller,kyavserver,kynputserver,kybernow-pyrowave-check} "$APP/Contents/MacOS/"
# L'outil par lequel Admin essaie l'encodeur (docs/profil-auto.md), contre le
# FFmpeg de Kyber (rootfs) ; avec KYBER_FROM_APP, celui de l'app donnée s'il y est.
if [ -n "${KYBER_FROM_APP:-}" ] && [ -x "$KYBER_FROM_APP/Contents/MacOS/kybernow-encoder-check" ]; then
    cp "$KYBER_FROM_APP/Contents/MacOS/kybernow-encoder-check" "$APP/Contents/MacOS/"
else
    "$ROOT/server/encoder-check/build.sh" macos "$(cd "${KYBER_DIR:-$ROOT/third_party/kyber-desktop-macos}" && pwd -P)/rootfs-arm64-macos" \
        "$APP/Contents/MacOS/kybernow-encoder-check"
fi
# L'aide du micro de l'appareil (docs/micro.md, flux montant du correctif 0085), à côté de
# kycontroller ; libopus de Contents/Frameworks.
"$ROOT/server/micro/build.sh" macos "$(cd "${KYBER_DIR:-$ROOT/third_party/kyber-desktop-macos}" && pwd -P)/rootfs-arm64-macos" \
    "$APP/Contents/MacOS/kybernow-micro"
cp -R "$KYAPP/Contents/Frameworks/." "$APP/Contents/Frameworks/"
cp "$KYAPP/Contents/Resources/kyber_config.toml" "$APP/Contents/Resources/kyber/"
cp "$ROOT/server/admin/target/release/kyber-admin" "$AGENT" "$UI" "$APP/Contents/MacOS/"
cp "$CONSOLE" "$APP/Contents/MacOS/kybernow-console"
cp -R "$DRIVER" "$APP/Contents/Resources/KyberNow.driver"
# Déjà signée (avec son profil s'il existe) : copiée telle quelle.
mkdir -p "$APP/Contents/Helpers"
ditto "$GAMEPADS" "$APP/Contents/Helpers/KyberNow Manettes.app"
APP_ENTITLEMENTS="$ENTITLEMENTS"
if [ -n "$CAMERA_EXT" ]; then
    mkdir -p "$APP/Contents/Library/SystemExtensions"
    ditto "$CAMERA_EXT" "$APP/Contents/Library/SystemExtensions/$(basename "$CAMERA_EXT")"
    cp "$WORK/kybernow-camera" "$APP/Contents/MacOS/"
    cp "$CAMERA_PROFILE" "$APP/Contents/embedded.provisionprofile"
    APP_ENTITLEMENTS="$ROOT/server/macos/station-camera.entitlements"
fi
cp "$ICNS" "$APP/Contents/Resources/AppIcon.icns"
# Moteur du client web (invités du navigateur, /link) : la version officielle
# de Kyber 0.30, puis notre moteur par-dessus, comme la surcouche Windows.
# Ceux du third_party/ de cet arbre s'il les a (arbre de construction de
# release.sh : le moteur de la Station Windows de la même version), sinon
# ceux du dépôt principal.
WEB_TP="$ROOT/third_party"
[ -f "$WEB_TP/kyber-web-out/kyclient_wasm_bg.wasm" ] && [ -d "$WEB_TP/payload/kyber-0.30.0/webclient" ] || WEB_TP="$MAIN/third_party"
WEB_OFFICIAL="$WEB_TP/payload/kyber-0.30.0/webclient"
WEB_ENGINE="$WEB_TP/kyber-web-out"
if [ -d "$WEB_OFFICIAL" ] && [ -f "$WEB_ENGINE/kyclient_wasm_bg.wasm" ]; then
    mkdir -p "$APP/Contents/Resources/webclient"
    cp -R "$WEB_OFFICIAL/." "$APP/Contents/Resources/webclient/"
    # Le moteur et l'interface de Kyber de la même version (server/kyber-patches/build.sh).
    cp -R "$WEB_ENGINE/." "$APP/Contents/Resources/webclient/"
    cp "$WEB_TP/payload/kyber-0.30.0/license.txt" "$APP/Contents/Resources/licenses/Kyber.txt" 2>/dev/null || true
else
    echo "    moteur web absent ($WEB_OFFICIAL, $WEB_ENGINE) : pas d'invité du navigateur" >&2
fi
cp "$ROOT/third_party/kyber-desktop-macos/COPYING.AGPLv3" "$APP/Contents/Resources/licenses/AGPL-3.0.txt"
cp "$ROOT/server/installer/resources/THIRD-PARTY.txt" "$APP/Contents/Resources/licenses/"
info_plist "KyberNow Station" "$BUNDLE_ID" "KyberNow Station" "    <key>LSUIElement</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>KyberNow Station lit le son de la session sur la sortie KyberNow pour l'envoyer à vos appareils. Aucun vrai micro n'est écouté.</string>
" > "$APP/Contents/Info.plist"
localized "$APP" "KyberNow Station" "KyberNow Station" \
    "\"NSMicrophoneUsageDescription\" = \"KyberNow Station lit le son de la session sur la sortie KyberNow pour l'envoyer à vos appareils. Aucun vrai micro n'est écouté.\";
" "\"NSMicrophoneUsageDescription\" = \"KyberNow Station reads the session's sound on the KyberNow output to send it to your devices. No real microphone is listened to.\";
"
# Le nom du compte de ce poste, dans les messages du code compilé. Ni les aides, ni l'extension de la
# caméra : déjà signées avec leur profil, elles sont vérifiées telles quelles, plus bas.
"$ROOT/scripts/chemins-neutres.py" "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources"
# Signature de l'intérieur vers l'extérieur : bibliothèques, sortie son,
# exécutables, puis le paquet. Le droit audio-input (lire une entrée son) pour
# ceux qui en lisent une seulement (STMAC-04) : kyavserver (le son de la
# session, sur le retour de la sortie KyberNow) et kybernow-micro ; l'app
# elle-même le garde pour demander l'autorisation du micro.
find "$APP/Contents/Frameworks" -type f -name '*.dylib' -print0 | while IFS= read -r -d '' lib; do sign "$lib"; done
sign "$APP/Contents/Resources/KyberNow.driver"
for exe in kyavserver kybernow-micro; do
    sign --entitlements "$ENTITLEMENTS" -i "$BUNDLE_ID.$exe" "$APP/Contents/MacOS/$exe"
done
for exe in kycontroller kynputserver kybernow-pyrowave-check kybernow-encoder-check kyber-admin kybernow-display kybernow-ui kybernow-console; do
    sign -i "$BUNDLE_ID.$exe" "$APP/Contents/MacOS/$exe"
done
[ -n "$CAMERA_EXT" ] && sign -i "$BUNDLE_ID.kybernow-camera" "$APP/Contents/MacOS/kybernow-camera"
sign --entitlements "$APP_ENTITLEMENTS" "$APP"
codesign --verify --deep --strict "$APP"
"$ROOT/scripts/dependances-mac.sh" "$APP"
if [ "$NOTARIZE" = 1 ]; then
    step "Notarisation de l'app (Apple, quelques minutes)"
    ditto -c -k --keepParent "$APP" "$WORK/notarisation-app.zip"
    xcrun notarytool submit "$WORK/notarisation-app.zip" --keychain-profile kybernow --wait --timeout 30m
    rm "$WORK/notarisation-app.zip"
    xcrun stapler staple "$APP"
fi

step "KyberNow-Station-Mac-update.zip"
# Paquet de mise à jour : l'app seule (Admin la vérifie contre le manifeste
# signé, l'applicateur revérifie sa signature avant de la mettre en place).
rm -f "$OUT/KyberNow-Station-Mac-update.zip"
ditto -c -k --keepParent "$APP" "$OUT/KyberNow-Station-Mac-update.zip"

# Installateur et désinstalleur : la même interface (kybernow-ui).
window_app() {
    local path="$1" id="$2" fr="$3" en="$4" extra="${5:-}"
    rm -rf "$path"
    mkdir -p "$path/Contents/MacOS" "$path/Contents/Resources"
    cp "$UI" "$path/Contents/MacOS/kybernow-ui"
    "$ROOT/scripts/chemins-neutres.py" "$path/Contents/MacOS"
    cp "$ICNS" "$path/Contents/Resources/AppIcon.icns"
    info_plist kybernow-ui "$id" "$en" "    <key>LSHasLocalizedDisplayName</key><true/>
$extra" > "$path/Contents/Info.plist"
    localized "$path" "$fr" "$en"
}

step "Install KyberNow Station.app"
INSTALLER="$OUT/Install KyberNow Station.app"
window_app "$INSTALLER" "$BUNDLE_ID.installer" "Installer KyberNow Station" "Install KyberNow Station"
ditto "$APP" "$INSTALLER/Contents/Resources/KyberNow Station.app"
sign "$INSTALLER/Contents/MacOS/kybernow-ui"
sign "$INSTALLER"
codesign --verify --deep --strict "$INSTALLER"

step "Uninstall KyberNow Station.app"
UNINSTALLER="$OUT/Uninstall KyberNow Station.app"
window_app "$UNINSTALLER" "$BUNDLE_ID.uninstaller" "Désinstaller KyberNow Station" "Uninstall KyberNow Station" \
    "    <key>KyberNowMode</key><string>uninstall</string>
"
sign "$UNINSTALLER/Contents/MacOS/kybernow-ui"
sign "$UNINSTALLER"
codesign --verify --deep --strict "$UNINSTALLER"

step "KyberNow-Station-Mac.dmg"
DMG="$OUT/KyberNow-Station-Mac.dmg"
STAGE="$WORK/dmg"
rm -rf "$STAGE" "$DMG"
mkdir -p "$STAGE"
ditto "$INSTALLER" "$STAGE/Install KyberNow Station.app"
ditto "$UNINSTALLER" "$STAGE/Uninstall KyberNow Station.app"
hdiutil create -quiet -volname "KyberNow Station" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
codesign -f -s "$IDENTITY" --timestamp "$DMG"

if [ "$NOTARIZE" = 1 ]; then
    step "Notarisation du .dmg (Apple, quelques minutes)"
    xcrun notarytool submit "$DMG" --keychain-profile kybernow --wait --timeout 30m
    xcrun stapler staple "$DMG"
    spctl --assess --type open --context context:primary-signature -vv "$DMG"
fi

step "Fait"
du -sh "$APP" "$DMG" "$OUT/KyberNow-Station-Mac-update.zip" | sed 's|'"$OUT"'/||'
echo "$DMG"
