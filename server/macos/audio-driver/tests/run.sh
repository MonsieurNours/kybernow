#!/bin/bash
# Essai du module son sans l'installer ni jouer de son (voir pad.c).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$(mktemp -d)"; trap 'rm -rf "$OUT"' EXIT
clang -O1 -g -fsanitize=address,undefined -Wall -Wextra -Werror -Wno-unused-function -Wno-format-extra-args \
    -framework CoreAudio -framework CoreFoundation -o "$OUT/pad" "$HERE/pad.c"
"$OUT/pad"
