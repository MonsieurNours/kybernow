#!/bin/bash
# Compile KyberNow Link pour les téléviseurs LG (webOS) : le binaire natif
# kybernow-webos (cœur client apps/core et couche webOS apps/webos), avec la
# SDL2 de webOS (et apps/webos/sdl-patches), les correctifs KyberNow de Kyber
# (apps/macos/kyber-patches, puis apps/webos/kyber-patches), libkynput (sans
# SDL : les manettes passent par l'app), libopus, les encodeurs ac3 et eac3 de
# FFmpeg et les fonctions vides de VLC.
# Puis le paquet .ipk (scripts/package.sh), sauf avec --no-package.
#
#   apps/webos/scripts/build.sh               binaire et paquet
#   apps/webos/scripts/build.sh --check       cargo check seul
#   apps/webos/scripts/build.sh --debug       sans optimisation
#   apps/webos/scripts/build.sh --no-package  binaire seul
#   apps/webos/scripts/build.sh --essai       une app à part, « KyberNow Link essai », à côté de la vraie et
#                                             sans toucher à ses réglages (dist/essai/)
#   apps/webos/scripts/build.sh --store       version du LG Content Store (docs/lg-content-store.md) :
#                                             dossier de compilation target/webos-store, paquet dans dist/store
#
# Chaîne de compilation : celle de webosbrew (openlgtv/buildroot-nc4, gcc 16,
# glibc 2.12, armv7 softfp), dans third_party/webos-toolchain ou WEBOS_TOOLCHAIN ;
# téléchargée si absente (Linux x86_64, ou native-toolchain sur Mac Apple
# Silicon). Cible Rust armv7-unknown-linux-gnueabi.
#
# S'arrête à la première erreur sans toucher au binaire déjà en place.
set -euo pipefail

HERE="$(cd "$(dirname "$0")/.." && pwd)"
APPS="$(cd "$HERE/.." && pwd)"
ROOT="$(cd "$APPS/.." && pwd)"
mkdir -p "$ROOT/third_party"
THIRD_PARTY="$(cd "$ROOT/third_party" && pwd -P)"
# Versions (FFmpeg, Opus, Rust) et cargo_quiet : scripts/kyber-toolchain.sh.
. "$ROOT/scripts/kyber-toolchain.sh"
KYBER="$THIRD_PARTY/kyber-desktop"
KYSDK="$KYBER/kysdk"
OPUS_SRC="$THIRD_PARTY/opus-$KYBER_OPUS"
TARGET=armv7-unknown-linux-gnueabi
PREFIX="$KYBER/rootfs-$TARGET"
# Chaîne figée sur une version (TRANS-21 : `latest` changeait sous nos pieds).
TOOLCHAIN_URL="https://github.com/openlgtv/buildroot-nc4/releases/download/2026.08-webos/arm-webos-linux-gnueabi_sdk-buildroot-x86_64.tar.gz"
# Dossiers temporaires de la construction : retirés à la sortie, même sur une erreur.
TEMPS=()
cleanup_temps() { [ ${#TEMPS[@]} -eq 0 ] || rm -rf "${TEMPS[@]}"; }
trap cleanup_temps EXIT
# Pose NEW_TEMP (appelée hors d'un `$(…)`, pour que le dossier soit retenu par `cleanup_temps`).
new_temp() { NEW_TEMP="$(mktemp -d "${TMPDIR:-/tmp}/kybernow-$1.XXXXXX")"; TEMPS+=("$NEW_TEMP"); }
# Télécharge `url` dans un fichier, vérifie son sha256 s'il est donné, l'extrait dans un dossier temporaire
# (`tar` avec `flags`) et pose FETCHED sur ce dossier : une coupure ne laisse jamais de sources à moitié là.
fetch_extract() {
    local url="$1" flags="$2" sha="${3:-}" tmp
    new_temp fetch
    tmp="$NEW_TEMP"
    curl -fsSL -o "$tmp/archive" "$url"
    if [ -n "$sha" ]; then
        [ "$(kyber_sha256 < "$tmp/archive")" = "$sha" ] || { echo "Somme de contrôle fausse pour $url" >&2; exit 1; }
    fi
    mkdir "$tmp/out"
    tar "$flags" -f "$tmp/archive" -C "$tmp/out"
    rm -f "$tmp/archive"
    FETCHED="$tmp/out"
}

COMMAND=build
PROFILE=release
PACKAGE=1
STORE=0
ESSAI=0
while [ $# -gt 0 ]; do
    case "$1" in
        --check) COMMAND=check; PACKAGE=0 ;;
        --debug) PROFILE=debug ;;
        --no-package) PACKAGE=0 ;;
        --store) STORE=1 ;;
        --essai) ESSAI=1 ;;
        *) echo "Option inconnue : $1" >&2; exit 1 ;;
    esac
    shift
done

[ -d "$KYSDK/kyctl" ] || { echo "SDK Kyber introuvable dans $KYSDK (voir docs/build-notes.md)" >&2; exit 1; }

# La chaîne de webosbrew : celle de Linux x86_64 (buildroot-nc4) ou celle
# du Mac Apple Silicon (native-toolchain, gcc 12, glibc 2.12), téléchargée
# une fois.
MAC_TOOLCHAIN_URL="https://github.com/webosbrew/native-toolchain/releases/download/webos-d7ed7ee.6/arm-webos-linux-gnueabi_sdk-buildroot_darwin-arm64.tar.bz2"
if [ -z "${WEBOS_TOOLCHAIN:-}" ]; then
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) TC_DIR="$THIRD_PARTY/webos-toolchain" TC_URL="$TOOLCHAIN_URL" TC_TAR=xz ;;
        Darwin-arm64) TC_DIR="$THIRD_PARTY/webos-toolchain-mac" TC_URL="$MAC_TOOLCHAIN_URL" TC_TAR=xj ;;
        *) echo "Chaîne webOS : posez WEBOS_TOOLCHAIN (github.com/webosbrew/native-toolchain)" >&2; exit 1 ;;
    esac
    WEBOS_TOOLCHAIN="$TC_DIR/arm-webos-linux-gnueabi_sdk-buildroot"
    if [ ! -x "$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-gcc" ]; then
        echo "==> chaîne webOS dans $TC_DIR"
        mkdir -p "$TC_DIR"
        fetch_extract "$TC_URL" "$TC_TAR"
        rm -rf "$WEBOS_TOOLCHAIN"
        mv "$FETCHED/arm-webos-linux-gnueabi_sdk-buildroot" "$WEBOS_TOOLCHAIN"
        touch "$WEBOS_TOOLCHAIN/.kybernow-relocating"
    fi
    # Relogée juste après le téléchargement ; un relogement interrompu (le marqueur est encore là) est refait à la
    # construction suivante (TRANS-21 : il ne l'était jamais). Une chaîne déjà en place, sans marqueur, n'est pas
    # touchée (les arbres la partagent par un lien).
    if [ -f "$WEBOS_TOOLCHAIN/.kybernow-relocating" ]; then
        (cd "$WEBOS_TOOLCHAIN" && ./relocate-sdk.sh >/dev/null)
        rm -f "$WEBOS_TOOLCHAIN/.kybernow-relocating"
    fi
fi
export WEBOS_TOOLCHAIN
SYSROOT="$WEBOS_TOOLCHAIN/arm-webos-linux-gnueabi/sysroot"
export WEBOS_SYSROOT="$SYSROOT"

# SDL2 de webosbrew (2.30.12-webos.6) : la SDL du
# téléviseur est ancienne et sans les réglages de webOS (touches Retour et
# Accueil, manettes en jeu). Compilée une fois, embarquée dans le paquet.
SDL_TAG="release-2.30.12-webos.6"
SDL_SRC="$THIRD_PARTY/sdl-webos"
export SDL_PREFIX="$THIRD_PARTY/sdl-webos-dist"
# Correctifs de KyberNow à SDL (apps/webos/sdl-patches) : la relecture de
# /dev/input, pour les manettes allumées après le lancement. Un correctif
# nouveau ou changé force la recompilation.
SDL_STAMP="$SDL_PREFIX/.kybernow-patches"
patches_sum="$(cat "$HERE"/sdl-patches/*.patch 2>/dev/null | shasum | cut -c1-16)"
if [ -f "$SDL_PREFIX/lib/libSDL2-2.0.so.0" ] && [ "$(cat "$SDL_STAMP" 2>/dev/null)" != "$patches_sum" ]; then
    rm -rf "$SDL_PREFIX" "$SDL_SRC/build"
fi
if [ ! -f "$SDL_PREFIX/lib/libSDL2-2.0.so.0" ]; then
    [ -f "$SDL_SRC/CMakeLists.txt" ] || git clone -q --depth 1 --branch "$SDL_TAG" https://github.com/webosbrew/SDL-webOS.git "$SDL_SRC"
    for patch in "$HERE"/sdl-patches/*.patch; do
        [ -f "$patch" ] || continue
        if git -C "$SDL_SRC" apply --check "$patch" 2>/dev/null; then
            git -C "$SDL_SRC" apply "$patch" && echo "==> SDL : $(basename "$patch") appliqué"
        elif ! git -C "$SDL_SRC" apply --reverse --check "$patch" 2>/dev/null; then
            echo "Correctif SDL $(basename "$patch") inapplicable" >&2
            exit 1
        fi
    done
    echo "==> SDL2 de webOS ($SDL_TAG) dans $SDL_PREFIX"
    cmake -S "$SDL_SRC" -B "$SDL_SRC/build" -DCMAKE_TOOLCHAIN_FILE="$WEBOS_TOOLCHAIN/share/buildroot/toolchainfile.cmake" \
        -DCMAKE_BUILD_TYPE=Release -DWEBOS=ON -DSDL_OFFSCREEN=OFF -DSDL_DISKAUDIO=OFF -DSDL_DUMMYAUDIO=OFF \
        -DSDL_DUMMYVIDEO=OFF -DSDL_KMSDRM=OFF -DSDL_VENDOR_INFO="webOS Backport" -DSDL_WEBOS_BROKEN_ABI=OFF \
        -DSDL_TEST=OFF -DSDL_STATIC=OFF -DCMAKE_INSTALL_PREFIX="$SDL_PREFIX" >/dev/null
    cmake --build "$SDL_SRC/build" -j"$(nproc 2>/dev/null || echo 4)" >/dev/null
    cmake --install "$SDL_SRC/build" >/dev/null
    [ -f "$SDL_PREFIX/lib/libSDL2-2.0.so.0" ] || { echo "SDL2 de webOS non construite" >&2; exit 1; }
    echo "$patches_sum" > "$SDL_STAMP"
fi

export PATH="$HOME/.cargo/bin:$PATH"
[ -d /opt/homebrew/opt/rustup/bin ] && export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
rustup target list --installed 2>/dev/null | grep -qx "$TARGET" || {
    echo "Cible Rust $TARGET absente : rustup target add $TARGET" >&2
    exit 1
}
kyber_toolchain_check rustc

CC_SHIM="$HERE/scripts/cc.sh"
export CC_armv7_unknown_linux_gnueabi="$CC_SHIM"
export CXX_armv7_unknown_linux_gnueabi="$CC_SHIM"
export AR_armv7_unknown_linux_gnueabi="$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-gcc-ar"
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER="$CC_SHIM"
# Vrais registres VFP et NEON (la cible Rust « gnueabi » émule le calcul en
# virgule flottante sinon : dix fois plus lent), Cortex-A73 (puces LG depuis
# 2020) ; kynput en client seul (kybernow_webos) ; getrandom 0.3 par l'appel système direct (pas de /dev/urandom dans
# le bac à sable de l'app).
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_RUSTFLAGS="-C target-feature=+neon,+vfp3,-soft-float -C target-cpu=cortex-a73 --cfg getrandom_backend=\"linux_raw\" --cfg kybernow_webos"
export BINDGEN_EXTRA_CLANG_ARGS_armv7_unknown_linux_gnueabi="--target=arm-linux-gnueabi --sysroot=$SYSROOT"
export PKG_CONFIG_ALLOW_CROSS=1
export PKG_CONFIG_LIBDIR="$PREFIX/lib/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR=
export CARGO_PROFILE_RELEASE_STRIP=false

# Mêmes correctifs que les autres apps (image et son vers l'app, presse-papiers,
# mémoire de réception UDP).
# Puis ceux de webOS (apps/webos/kyber-patches : kynput en client seul).
# Jamais le correctif kyclient de PyroWave (0025) : les téléviseurs LG n'ont
# pas PyroWave (docs/pyrowave.md), et le cœur ne compile pas avec lui sans sa
# fonctionnalité pyrowave.
. "$ROOT/scripts/kyber-client-patches.sh"
KYBER_PYROWAVE=0 kyber_apply_app_patches "$KYSDK" "$HERE"/kyber-patches/*.patch || exit 1

# libkynput (API C de kynput, sans SDL), statique.
KYNPUT_STAMP="$(kyber_kynput_stamp "$KYSDK")"
if ! kyber_kynput_current "$PREFIX" "$KYNPUT_STAMP"; then
    kyber_toolchain_check cargo-c
    echo "==> libkynput ($TARGET) dans $PREFIX"
    mkdir -p "$PREFIX"
    (cd "$KYSDK/kynput" && cargo_quiet cargo cinstall -p kynput --target="$TARGET" \
        --release --library-type=staticlib --prefix="$PREFIX")
    [ -f "$PREFIX/lib/pkgconfig/kynput.pc" ] || { echo "libkynput non installée dans $PREFIX" >&2; exit 1; }
    kyber_kynput_mark "$PREFIX" "$KYNPUT_STAMP"
fi

# libopus (KYBER_OPUS, la version de Kyber 0.30), statique ; refaite quand la
# version change (marqueur, TRANS-19).
[ "$(cat "$PREFIX/lib/.kybernow-opus" 2>/dev/null)" = "$KYBER_OPUS" ] || rm -f "$PREFIX/lib/libopus.a"
if [ ! -f "$PREFIX/lib/libopus.a" ]; then
    if [ ! -f "$OPUS_SRC/CMakeLists.txt" ]; then
        echo "==> sources d'Opus $KYBER_OPUS dans $OPUS_SRC"
        git clone -q --depth 1 --branch "v$KYBER_OPUS" https://github.com/xiph/opus.git "$OPUS_SRC"
    fi
    echo "==> libopus ($TARGET) dans $PREFIX"
    new_temp opus
    build="$NEW_TEMP"
    cmake -S "$OPUS_SRC" -B "$build" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_TOOLCHAIN_FILE="$WEBOS_TOOLCHAIN/share/buildroot/toolchainfile.cmake" \
        -DCMAKE_INSTALL_PREFIX="$PREFIX" -DCMAKE_INSTALL_LIBDIR=lib -DCMAKE_POSITION_INDEPENDENT_CODE=ON -DOPUS_BUILD_PROGRAMS=OFF -DOPUS_BUILD_TESTING=OFF \
        -DOPUS_BUILD_SHARED_LIBRARY=OFF -DOPUS_DRED=OFF -DOPUS_OSCE=OFF >/dev/null
    cmake --build "$build" --target install -j"$(nproc 2>/dev/null || echo 4)" >/dev/null
    [ -f "$PREFIX/lib/libopus.a" ] || { echo "libopus non construite" >&2; exit 1; }
    echo "$KYBER_OPUS" > "$PREFIX/lib/.kybernow-opus"
fi

# Encodeur E-AC-3 (son 5.1 Dolby vers l'ampli) : FFmpeg (KYBER_FFMPEG) réduit à
# ses encodeurs ac3 et eac3 (libavcodec + libavutil, statiques, ~1,4 Mo, LGPL).
# Refait quand la version ou les options changent (marqueur, TRANS-19).
FFMPEG_VERSION=$KYBER_FFMPEG
FFMPEG_MARK="$FFMPEG_VERSION eac3-1"
FFMPEG_SRC="$THIRD_PARTY/ffmpeg-$FFMPEG_VERSION"
[ "$(cat "$PREFIX/lib/.kybernow-ffmpeg" 2>/dev/null)" = "$FFMPEG_MARK" ] || rm -f "$PREFIX/lib/libavcodec.a"
if [ ! -f "$PREFIX/lib/libavcodec.a" ]; then
    if [ ! -f "$FFMPEG_SRC/configure" ]; then
        echo "==> sources de FFmpeg $FFMPEG_VERSION dans $FFMPEG_SRC"
        fetch_extract "https://ffmpeg.org/releases/ffmpeg-$FFMPEG_VERSION.tar.xz" xJ "$KYBER_FFMPEG_SHA256"
        rm -rf "$FFMPEG_SRC"
        mv "$FETCHED/ffmpeg-$FFMPEG_VERSION" "$FFMPEG_SRC"
    fi
    echo "==> libavcodec (encodeurs ac3 et eac3, $TARGET) dans $PREFIX"
    new_temp ffmpeg
    build="$NEW_TEMP"
    # static_assert : la glibc 2.12 du téléviseur ne le définit pas. armv7-a générique (WEBOS-29) : les téléviseurs
    # vont du Cortex-A53 au A73, l'ordonnancement d'un seul d'entre eux ne vaut pas pour les autres.
    (cd "$build" && "$FFMPEG_SRC/configure" --enable-cross-compile --cross-prefix="$WEBOS_TOOLCHAIN/bin/arm-webos-linux-gnueabi-" \
        --arch=armv7 --cpu=armv7-a --target-os=linux --sysroot="$SYSROOT" --prefix="$PREFIX" \
        --disable-everything --disable-all --enable-avcodec --enable-avutil --enable-encoder=eac3 --enable-encoder=ac3 \
        --disable-programs --disable-doc --disable-network --disable-autodetect --enable-static --disable-shared --enable-pic --disable-debug \
        --extra-cflags="-mfpu=neon -O2 -Dstatic_assert=_Static_assert" >/dev/null && make -j"$(nproc 2>/dev/null || sysctl -n hw.ncpu)" >/dev/null && make install >/dev/null)
    [ -f "$PREFIX/lib/libavcodec.a" ] || { echo "libavcodec non construite" >&2; exit 1; }
    echo "$FFMPEG_MARK" > "$PREFIX/lib/.kybernow-ffmpeg"
fi

# libvlc.pc sans bibliothèque (fonctions vides dans le binaire, build.rs).
if [ ! -f "$PREFIX/lib/pkgconfig/libvlc.pc" ]; then
    mkdir -p "$PREFIX/lib/pkgconfig"
    cat > "$PREFIX/lib/pkgconfig/libvlc.pc" <<'PC'
# Écrit par apps/webos/scripts/build.sh : VLC n'est jamais appelé sur webOS,
# ses fonctions sont fournies vides par le binaire.
Name: libvlc
Description: VLC absent (fonctions vides)
Version: 4.0.0
Libs:
Cflags:
PC
fi

flags=()
[ "$PROFILE" = release ] && flags+=(--release)
[ "$STORE$ESSAI" = 11 ] && { echo "--store ou --essai, pas les deux" >&2; exit 2; }
# Seule --essai change d'identifiant : rien ne se prend dans l'environnement.
unset KYBERNOW_APP_ID
[ "$ESSAI" = 1 ] && export KYBERNOW_APP_ID=fr.leslignesclaires.kybernow.essai
# La version du store dans son propre dossier : jamais confondue avec celle du mode développeur par package.sh.
if [ "$STORE" = 1 ]; then
    export CARGO_TARGET_DIR="$APPS/target/webos-store"
    flags+=(--features store)
fi
echo "==> cargo $COMMAND kybernow-webos ($TARGET, $PROFILE$([ "$STORE" = 1 ] && echo ", store"))"
started=$(date +%s)
(cd "$APPS" && cargo_quiet cargo "$COMMAND" -p kybernow-webos ${flags[@]+"${flags[@]}"} --target "$TARGET")
[ "$COMMAND" = build ] || { echo "    vérifié ($(( $(date +%s) - started )) s)"; exit 0; }
bin="${CARGO_TARGET_DIR:-$APPS/target}/$TARGET/$PROFILE/kybernow-webos"
[ -f "$bin" ] || { echo "$bin absent" >&2; exit 1; }
echo "    $bin ($(du -h "$bin" | cut -f1), $(( $(date +%s) - started )) s)"
if [ "$PACKAGE" = 1 ]; then
    if [ "$STORE" = 1 ]; then "$HERE/scripts/package.sh" "$PROFILE" --store; elif [ "$ESSAI" = 1 ]; then "$HERE/scripts/package.sh" "$PROFILE" --essai; else "$HERE/scripts/package.sh" "$PROFILE"; fi
fi
exit 0
