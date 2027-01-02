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
# Pour l'agrandissement : une page de traits et de lettres en 1440p, et la même réduite de moitié, presque sans perte.
motif="color=white:size=2560x1440,drawgrid=w=90:h=54:t=3:c=0x2050a0,rotate=0.12:c=0xf0e8d0"
brut=(-hide_banner -loglevel error -y)
ffmpeg "${brut[@]}" -f lavfi -i "$motif" -frames:v 1 -pix_fmt rgba -f rawvideo "$WORK/originale.rgba"
ffmpeg "${brut[@]}" -f rawvideo -pix_fmt rgba -s 2560x1440 -i "$WORK/originale.rgba" -vf scale=1280:720:flags=area -pix_fmt rgba -f rawvideo "$WORK/reduite.rgba"
ffmpeg "${brut[@]}" -stream_loop 29 -f rawvideo -pix_fmt rgba -s 1280x720 -r 60 -i "$WORK/reduite.rgba" -vf scale=out_color_matrix=bt709:out_range=tv \
    -pix_fmt yuv420p -colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv -c:v libx264 -qp 8 -preset veryfast -tune zerolatency -g 30 -bf 0 -x264-params slices=1:sliced-threads=0 -f h264 "$WORK/reduite.h264"
# La même après le H.264, pour les deux passes Vulkan : elles reçoivent ce que le décodeur donne à OpenGL ES.
ffmpeg "${brut[@]}" -i "$WORK/reduite.h264" -frames:v 1 -vf scale=in_color_matrix=bt709:in_range=tv -pix_fmt rgba -f rawvideo "$WORK/decodee.rgba"
"$ADB" shell mkdir -p $D
"$ADB" push -q "$tool" "$WORK"/essai.h26[45] "$WORK"/reduite.* "$WORK/originale.rgba" $D/ >/dev/null
"$ADB" shell "cd $D && chmod 755 kybernow_essais && KN_FLUX=$D TMPDIR=$D ./kybernow_essais --nocapture --test-threads=1 $*"
# tests/agrandir/run.sh compare ensuite les deux dessins.
if [ -n "${KN_GARDER:-}" ]; then
    cp "$WORK/originale.rgba" "$WORK/decodee.rgba" "$KN_GARDER/"
    "$ADB" pull -q $D/agrandie.rgba "$KN_GARDER/" >/dev/null
fi
