#!/bin/bash
# L'agrandissement de l'image (docs/agrandissement.md) sur l'appareil ou
# l'émulateur branché (adb), sans ordinateur distant.
#   1. Le chemin du décodeur : le vrai fil de l'image, MediaCodec et OpenGL ES
#      (les essais `agrandir` de tests/decodeur/run.sh).
#   2. Les deux passes Vulkan de PyroWave, seules : la même page réduite de
#      moitié, puis agrandie, comparée à l'original et au résultat d'OpenGL ES.
#
#   apps/android/scripts/build-native.sh --essais --target aarch64-linux-android
#   apps/android/tests/agrandir/run.sh
#
# Prérequis : ffmpeg (libx264, libx265) et python3 sur l'ordinateur.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$(cd "$HERE/../../.." && pwd)"
ADB="${ADB:-$(command -v adb || echo "$HOME/Library/Android/sdk/platform-tools/adb")}"
KN_GARDER="$(mktemp -d)"
export KN_GARDER
D=/data/local/tmp/kn_agrandir
trap 'rm -rf "$KN_GARDER"; "$ADB" shell rm -rf $D >/dev/null 2>&1 || true' EXIT
"$HERE/../decodeur/run.sh" agrandir

abi=$("$ADB" shell getprop ro.product.cpu.abi | tr -d '\r')
tool="${CARGO_TARGET_DIR:-$APPS/target}/pyrowave-android/$abi/kn_enlarge_test"
[ -x "$tool" ] || { echo "Outil absent pour $abi : $tool (apps/android/scripts/build-native.sh)" >&2; exit 1; }
"$ADB" shell mkdir -p $D
"$ADB" push -q "$tool" "$KN_GARDER/decodee.rgba" $D/ >/dev/null
"$ADB" shell "chmod 755 $D/kn_enlarge_test && $D/kn_enlarge_test $D/decodee.rgba 1280 720 $D/vulkan.rgba 2560 1440 0.4" || { [ $? = 2 ] && { echo "Pas de Vulkan 1.3 ici : passes de PyroWave pas essayées."; exit 0; }; exit 1; }
"$ADB" pull -q $D/vulkan.rgba "$KN_GARDER/" >/dev/null
python3 - "$KN_GARDER" <<'P'
import sys
d = sys.argv[1]
read = lambda n: open(f"{d}/{n}.rgba", "rb").read()
original, vulkan, gl = read("originale"), read("vulkan"), read("agrandie")
def gap(a, b):
    # Un pixel sur sept suffit, et va bien plus vite.
    return sum((a[i + c] - b[i + c]) ** 2 for i in range(0, len(a), 28) for c in range(3)) / (len(a) // 28 * 3)
# Le fond crème, loin des traits : la couleur doit être celle de l'original.
spot = lambda a: tuple(a[(60 * 2560 + 60) * 4 + c] for c in range(3))
print("fond :", *(f"{n} {spot(a)}" for n, a in (("original", original), ("OpenGL ES", gl), ("Vulkan", vulkan))))
v, g, both = gap(original, vulkan), gap(original, gl), gap(vulkan, gl)
print(f"écart à l'original : Vulkan {v:.0f}, OpenGL ES {g:.0f} ; entre eux {both:.0f}")
sys.exit(0 if v < 1.1 * g and both < 30 else 1)
P
