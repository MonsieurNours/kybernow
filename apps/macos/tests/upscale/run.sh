#!/bin/bash
# Agrandissement net de l'image (docs/agrandissement.md), hors écran, avec le
# vrai rendu de KyberKit et la règle du cœur (Vendor/Frameworks/libkybernow :
# apps/apple/scripts/build-apple.sh d'abord).
#   run.sh                       ce qui doit rester vrai
#   run.sh nettete [scène]       lettres et jeux, étirés ou agrandis, face à la même image dessinée à la taille de l'écran
#   run.sh cout                  ce que chaque image coûte à la puce graphique, au rythme d'une session (rien d'autre en même temps)
#   run.sh fenetre               une fenêtre à l'écran pendant une demi-minute : retard jusqu'à l'écran, image immobile et fenêtre qui bouge
# Les mesures dessinent par rafales d'une seconde ou deux, avec du repos entre
# elles ; une seule à la fois sur le Mac, jamais pendant une compilation.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
KIT="$HERE/../../KyberKit"
PW="$HERE/../../PyroWave"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$HERE/../../../.."
for f in pyrowave_common.mm pyrowave_decoder.mm pyrowave_bitstream.cpp; do
    clang++ -std=c++17 -O2 -fobjc-arc -c "$PW/upstream/$f" -o "$WORK/$f.o"
done
if ! log="$(swiftc -O -D DEBUG -o "$WORK/upscale" "$HERE/main.swift" "$HERE/scenes.swift" \
    "$KIT/AV1.swift" "$KIT/VideoDecoder.swift" "$KIT/PyroWaveDecoder.swift" "$KIT/PyroWaveConfig.swift" "$KIT/DecoderCapabilities.swift" \
    "$KIT/VideoRenderer.swift" "$KIT/Overlays.swift" "$KIT/MetalSurface.swift" "$KIT/HDRVideoLayer.swift" "$HERE/../common/hdr-stub.swift" "$KIT/HDRShader.swift" "$KIT/Upscaler.swift" "$KIT/LatencyReporting.swift" \
    -I "$KIT/../Vendor/include" -I "$KIT/../Vendor/KyberNow/include" -I "$PW/module" -L "$KIT/../Vendor/Frameworks" -lkyclient.0.1 -lkybernow \
    -Xlinker -rpath -Xlinker "$KIT/../Vendor/Frameworks" "$WORK"/pyrowave_*.o -lc++ -framework IOSurface 2>&1)"; then
    echo "$log" | grep -E "error" >&2 || echo "$log" >&2
    exit 1
fi
"$WORK/upscale" "$@"
[ $# -gt 0 ] || KN_HDR_LAYER=linear "$WORK/upscale"
