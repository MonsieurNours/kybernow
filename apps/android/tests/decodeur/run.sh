#!/bin/bash
# Essai du décodeur d'image d'Android sur l'appareil ou l'émulateur branché
# (adb), sans ordinateur distant : le vrai fil de l'image de l'app
# (jni/src/video.rs), le vrai MediaCodec, une mire H.264 et HEVC en 1080p à 60
# images par seconde livrée comme par Kyber, et des décodeurs rendus muets ou
# mourants à certains paliers (docs/link-ui.md, « Image qui ne démarre pas »).
# Les essais du pont qui ne touchent pas MediaCodec passent aussi.
#
#   apps/android/scripts/build-native.sh --essais --target aarch64-linux-android
#   apps/android/tests/decodeur/run.sh                   tous
#   apps/android/tests/decodeur/run.sh un_decodeur       ceux de ce nom
#   ANDROID_SERIAL=… apps/android/tests/decodeur/run.sh  un appareil parmi plusieurs
#
# Prérequis : ffmpeg avec libx264 et libx265 sur l'ordinateur.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$(cd "$HERE/../../.." && pwd)"
ADB="${ADB:-$(command -v adb || echo "$HOME/Library/Android/sdk/platform-tools/adb")}"
abi=$("$ADB" shell getprop ro.product.cpu.abi | tr -d '\r')
tool="${CARGO_TARGET_DIR:-$APPS/target}/essais-android/$abi/kybernow_essais"
[ -x "$tool" ] || { echo "Essais absents pour $abi : $tool (apps/android/scripts/build-native.sh --essais)" >&2; exit 1; }
echo "Appareil : $("$ADB" shell getprop ro.product.model | tr -d '\r') ($abi, Android $("$ADB" shell getprop ro.build.version.release | tr -d '\r'))"

WORK="$(mktemp -d)"
D=/data/local/tmp/kn_decodeur
trap 'rm -rf "$WORK"; "$ADB" shell rm -rf $D >/dev/null 2>&1 || true' EXIT
mire=(-hide_banner -loglevel error -y -f lavfi -i "testsrc2=size=1920x1080:rate=60" -frames:v 120 -pix_fmt yuv420p -preset veryfast -tune zerolatency -b:v 8M)
ffmpeg "${mire[@]}" -c:v libx264 -g 120 -bf 0 -x264-params slices=1:sliced-threads=0 -f h264 "$WORK/essai.h264"
ffmpeg "${mire[@]}" -c:v libx265 -x265-params log-level=error:keyint=120:bframes=0:slices=1 -f hevc "$WORK/essai.h265"
"$ADB" shell mkdir -p $D
"$ADB" push -q "$tool" "$WORK/essai.h264" "$WORK/essai.h265" $D/ >/dev/null
"$ADB" shell "cd $D && chmod 755 kybernow_essais && KN_FLUX=$D TMPDIR=$D ./kybernow_essais --nocapture --test-threads=1 $*"
