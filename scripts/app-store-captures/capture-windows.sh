#!/bin/zsh
# Captures du vrai bureau Windows (VM Parallels « Windows 11 », session ouverte),
# aux proportions de chaque appareil, pour la session de démonstration de l'app.
#   capture-windows.sh [fr|en|all] [iphone|ipad|tv|all] [scène…]
# → brand/app-store/source/windows/<langue>/<appareil>-<scène>.png
# Le jeu (SuperTuxKart en démonstration) n'a pas de texte : capturé une fois,
# dans source/windows/<appareil>-jeu-<n>.png (plusieurs instants, à choisir).
# Circuit : KN_TRACK (cocoa_temple par défaut).
set -euo pipefail
here=${0:A:h}
repo=${here:h:h}
out=$repo/brand/app-store/source/windows
vm=$here/windows/vm.sh
VM=${KN_VM:-Windows 11}
langs=(${1:-all}); [[ $langs == all ]] && langs=(fr en)
targets=(${2:-all}); [[ $targets == all ]] && targets=(iphone ipad tv)
shift $(( $# < 2 ? $# : 2 ))
tmp=$(mktemp -d)
trap 'rm -rf $tmp' EXIT

# Définition de l'écran de la VM et zone gardée (x0,y0,x1,y1, en parts de l'écran),
# aux proportions de l'appareil : iPhone 2868 × 1320 (2,17:1), iPad 4:3, Apple TV 16:9.
# La zone s'arrête au-dessus du filigrane « Activer Windows » (VM non activée, à
# partir de 86 % de la hauteur) : sans la barre des tâches.
typeset -A mode jeumode box scenes
mode=(iphone "2560 1440" ipad "3840 2160" tv "3840 2160")
# Le jeu, en plein écran, n'a pas de filigrane : l'iPad le prend en 4:3 directement.
jeumode=(iphone "2560 1440" ipad "2048 1536" tv "3840 2160")
box=(iphone "0,0,1,0.8181" ipad "0.1813,0,0.8187,0.85" tv "0.075,0,0.925,0.85")
scenes=(iphone "bureau jeu" ipad "bureau document dessin notes jeu" tv "bureau jeu")

shot() { # shot <sortie.png> <appareil> <zone|plein> : capture, puis découpe aux proportions de l'appareil
  prlctl capture "$VM" --file $tmp/full.png >/dev/null
  python3 - $tmp/full.png $1 $2 $3 "$box[$2]" <<'PY'
import sys
from PIL import Image
src, dst, target, how, box = sys.argv[1:6]
ratio = {"iphone": 2868 / 1320, "ipad": 4 / 3, "tv": 16 / 9}[target]
im = Image.open(src).convert("RGB")
w, h = im.size
if how == "zone":
    x0, y0, x1, y1 = (float(v) for v in box.split(","))
    l, t, r, b = round(w * x0), round(h * y0), round(w * x1), round(h * y1)
else:  # le jeu en plein écran (pas de filigrane) : le centre, aux proportions
    l, t, r, b = 0, 0, w, h
cw, ch = r - l, b - t
if cw / ch > ratio:
    nw = round(ch * ratio); l += (cw - nw) // 2; r = l + nw
else:
    nh = round(cw / ratio); t += (ch - nh) // 2; b = t + nh
im = im.crop((l, t, r, b))
im.save(dst)
print(dst, im.size)
PY
}

for lang in $langs; do $vm prepare.ps1 $lang >/dev/null 2>&1 || true; done
$vm notepad-setup.ps1 >/dev/null
for target in $targets; do
  $vm display.ps1 ${=mode[$target]} >/dev/null
  sleep 3
  want=(${@:-${=scenes[$target]}})
  for scene in $want; do
    if [[ $scene == jeu ]]; then
      # Le jeu remplit l'écran : sur iPhone, le centre de l'image (le kart et la piste).
      $vm display.ps1 ${=jeumode[$target]} >/dev/null; sleep 3
      $vm scene.ps1 jeu fr 0,0,1,1 ${KN_TRACK:-cocoa_temple} >/dev/null
      sleep 30
      mkdir -p $out
      for n in 1 2 3 4 5 6; do shot $out/$target-jeu-$n.png $target plein; sleep 6; done
      $vm scene.ps1 vide fr >/dev/null
      $vm display.ps1 ${=mode[$target]} >/dev/null   # le jeu a pu changer la définition
      continue
    fi
    for lang in $langs; do
      mkdir -p $out/$lang
      $vm scene.ps1 $scene $lang $box[$target] >/dev/null
      sleep 3
      shot $out/$lang/$target-$scene.png $target zone
    done
  done
done
$vm scene.ps1 vide fr >/dev/null
