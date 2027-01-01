#!/bin/bash
# Paquet .ipk de l'app webOS, après scripts/build.sh : le binaire (sans les
# informations de débogage), la SDL2 de webOS dans lib/, les images et
# appinfo.json. Sortie : apps/webos/dist/fr.leslignesclaires.kybernow_<version>_arm.ipk
#
#   apps/webos/scripts/package.sh [release|debug] [--store | --essai]
#
# --essai : l'app d'essai (scripts/build.sh --essai), dans dist/essai/.
# --store : la version du LG Content Store (scripts/build.sh --store, dossier
# target/webos-store), dans dist/store/, à déposer sur LG Seller Lounge
# (docs/lg-content-store.md).
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
APPS="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$APPS/.." && pwd)"
PROFILE="${1:-release}"
STORE=0
[ "${2:-}" = --store ] && STORE=1
ESSAI=0
[ "${2:-}" = --essai ] && ESSAI=1
TARGET=armv7-unknown-linux-gnueabi
THIRD_PARTY="$(cd "$ROOT/third_party" && pwd -P)"
# La version de FFmpeg liée (scripts/kyber-toolchain.sh), pour sa licence.
. "$ROOT/scripts/kyber-toolchain.sh"
# La chaîne de scripts/build.sh (qui la passe par WEBOS_TOOLCHAIN) ; lancé
# seul, la même selon la machine : Linux x86_64 ou Mac Apple Silicon.
if [ -z "${WEBOS_TOOLCHAIN:-}" ]; then
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) WEBOS_TOOLCHAIN="$THIRD_PARTY/webos-toolchain/arm-webos-linux-gnueabi_sdk-buildroot" ;;
        Darwin-arm64) WEBOS_TOOLCHAIN="$THIRD_PARTY/webos-toolchain-mac/arm-webos-linux-gnueabi_sdk-buildroot" ;;
        *) echo "Chaîne webOS : posez WEBOS_TOOLCHAIN (github.com/webosbrew/native-toolchain)" >&2; exit 1 ;;
    esac
fi
SDL_PREFIX="${SDL_PREFIX:-$THIRD_PARTY/sdl-webos-dist}"
# CARGO_TARGET_DIR posé (un dossier de compilation à part, par exemple un worktree) : le binaire y est.
if [ "$STORE" = 1 ]; then
    BIN="$APPS/target/webos-store/$TARGET/$PROFILE/kybernow-webos"
else
    BIN="${CARGO_TARGET_DIR:-$APPS/target}/$TARGET/$PROFILE/kybernow-webos"
fi
VERSION="$(awk -F'"' '/^version *=/ {print $2; exit}' "$APPS/Cargo.toml")"
# Le LG Content Store refuse les versions sous 1.0.0 : la version store a le premier chiffre augmenté de 1
# (0.12.2 → 1.12.2, 1.0.0 → 2.0.0), toujours croissante (docs/lg-content-store.md). L'app affiche la version du projet.
if [ "$STORE" = 1 ]; then
    IFS=. read -r V_MAJOR V_REST <<< "$VERSION"
    VERSION="$((V_MAJOR + 1)).$V_REST"
fi
APP_ID=fr.leslignesclaires.kybernow
[ "$ESSAI" = 1 ] && APP_ID=fr.leslignesclaires.kybernow.essai

[ -f "$BIN" ] || { echo "$BIN absent : lancez scripts/build.sh$([ "$STORE" = 1 ] && echo " --store")" >&2; exit 1; }
[ -x "$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-strip" ] || { echo "Chaîne webOS absente de $WEBOS_TOOLCHAIN : lancez scripts/build.sh" >&2; exit 1; }
[ -f "$SDL_PREFIX/lib/libSDL2-2.0.so.0" ] || { echo "SDL2 de webOS absente de $SDL_PREFIX : lancez scripts/build.sh" >&2; exit 1; }

# Le programme et le paquet vont ensemble : les deux constructions partagent leur dossier.
if grep -aq fr.leslignesclaires.kybernow.essai "$BIN"; then DEDANS=1; else DEDANS=0; fi
[ "$DEDANS" = "$ESSAI" ] || { echo "$BIN n'est pas le programme attendu : relancez scripts/build.sh$([ "$ESSAI" = 1 ] && echo " --essai")" >&2; exit 1; }

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/kybernow-ipk.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
mkdir -p "$STAGE/bin" "$STAGE/lib" "$STAGE/licenses"
"$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-strip" --strip-debug -o "$STAGE/bin/kybernow-webos" "$BIN"
chmod 755 "$STAGE/bin/kybernow-webos"
cp -L "$SDL_PREFIX/lib/libSDL2-2.0.so.0" "$STAGE/lib/libSDL2-2.0.so.0"
"$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-strip" --strip-unneeded "$STAGE/lib/libSDL2-2.0.so.0"
cp "$HERE/webos/icon.png" "$HERE/webos/icon-large.png" "$HERE/webos/splash.png" "$STAGE/"
sed "s/@VERSION@/$VERSION/" "$HERE/webos/appinfo.json" > "$STAGE/appinfo.json"
[ "$ESSAI" = 1 ] && sed -i.bak -e "s/\"id\": \"[^\"]*\"/\"id\": \"$APP_ID\"/" -e 's/"title": "KyberNow Link"/"title": "KyberNow Link essai"/' "$STAGE/appinfo.json" && rm "$STAGE/appinfo.json.bak"
cp "$ROOT/brand/v2/fonts/OFL-Archivo.txt" "$ROOT/brand/v2/fonts/OFL-MartianMono.txt" "$STAGE/licenses/"
[ -f "$THIRD_PARTY/sdl-webos/LICENSE.txt" ] && cp "$THIRD_PARTY/sdl-webos/LICENSE.txt" "$STAGE/licenses/SDL2.txt"
# FFmpeg est toujours lié (E-AC-3) : sa licence aussi, sinon rien n'est empaqueté (TRANS-19).
FFMPEG_LICENSE="$THIRD_PARTY/ffmpeg-$KYBER_FFMPEG/COPYING.LGPLv2.1"
[ -f "$FFMPEG_LICENSE" ] || { echo "$FFMPEG_LICENSE absent : relancer apps/webos/scripts/build.sh" >&2; exit 1; }
cp "$FFMPEG_LICENSE" "$STAGE/licenses/FFmpeg-LGPL-2.1.txt"
[ -f "$ROOT/LICENSE" ] && cp "$ROOT/LICENSE" "$STAGE/licenses/KyberNow-AGPL-3.0.txt"

OUT="$HERE/dist"
[ "$STORE" = 1 ] && OUT="$HERE/dist/store"
[ "$ESSAI" = 1 ] && OUT="$HERE/dist/essai"
mkdir -p "$OUT"
python3 "$HERE/scripts/ipk.py" "$STAGE" "$VERSION" "$OUT/${APP_ID}_${VERSION}_arm.ipk"
