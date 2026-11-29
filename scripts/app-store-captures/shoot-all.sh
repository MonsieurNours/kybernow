#!/bin/zsh
# Toutes les captures brutes de l'app, en mode démonstration, avec le vrai bureau
# Windows (capture-windows.sh) à la place de la mire :
#   shoot-all.sh [fr|en|all] [iphone|ipad|tv|all] [numéro…]
# → brand/app-store/source/app/<langue>/<appareil>/<n>.png
# Simulateurs (KN_IPHONE, KN_IPAD, KN_TV) démarrés, app de build-apps.sh installée,
# iPhone en portrait, iPad en paysage (la session de l'iPhone passe seule en paysage).
set -euo pipefail
here=${0:A:h}
repo=${here:h:h}
src=$repo/brand/app-store/source
win=$src/windows
shoot=$here/shoot.sh
IPHONE=${KN_IPHONE:-iPhone 18 Pro Max}
IPAD=${KN_IPAD:-iPad Pro 13-inch (M5) (16GB)}
TV=${KN_TV:-Apple TV 4K (KyberNow)}
JEU_IPHONE=${KN_JEU_IPHONE:-4}   # instant de la course retenu (source/windows/<appareil>-jeu-<n>.png)
JEU_IPAD=${KN_JEU_IPAD:-1}
JEU_TV=${KN_JEU_TV:-4}
langs=(${1:-all}); [[ $langs == all ]] && langs=(fr en)
targets=(${2:-all}); [[ $targets == all ]] && targets=(iphone ipad tv)
shift $(( $# < 2 ? $# : 2 ))
only=($@)
want() { (( ${#only} == 0 )) || (( ${only[(Ie)$1]} )) }

udid() { xcrun simctl list devices booted | grep -F -- "    $1 (" | grep -oE '[0-9A-F-]{36}' | head -1 }

# Barre d'état des captures : 9:41, batterie pleine, Wi-Fi et réseau au maximum.
statusbar() {
  xcrun simctl status_bar $1 override --time "9:41" --batteryState discharging --batteryLevel 100 \
    --wifiBars 3 --cellularMode active --cellularBars 4 --operatorName " " >/dev/null
}

# Images des ordinateurs de l'accueil (« dernière image » d'une session) : la course
# pour la Tour (lisible derrière le titre), le bureau Windows pour l'Atelier.
pictures() { # pictures <langue> → dossier
  local dir=$src/ordinateurs/$1
  mkdir -p $dir
  python3 - $win/tv-jeu-$JEU_TV.png "$dir/Tour du bureau.jpg" $win/$1/ipad-notes.png "$dir/Atelier.jpg" <<'PY'
import sys
from PIL import Image
a = sys.argv[1:]
for s, d in zip(a[0::2], a[1::2]):
    im = Image.open(s).convert("RGB")
    im.thumbnail((1920, 1440))
    im.save(d, quality=88)
PY
  print $dir
}

# Le pointeur de la télécommande sur le bureau (Apple TV) : la flèche de Windows,
# à la taille où l'app la dessine (case de 48 points, soit 96 pixels sur l'image 4K).
pointer() { # pointer <entrée> <sortie>
  python3 - $1 $2 <<'PY'
import sys
from PIL import Image, ImageDraw
im = Image.open(sys.argv[1]).convert("RGB")
s = im.width / 3840 * 4.2
x0, y0 = int(im.width * 0.43), int(im.height * 0.47)
arrow = [(0, 0), (0, 17), (4, 13), (7, 20), (10, 19), (7, 12), (12, 12)]
pts = [(x0 + x * s, y0 + y * s) for x, y in arrow]
d = ImageDraw.Draw(im)
d.polygon(pts, fill="white", outline="black", width=max(2, int(s * 0.9)))
im.save(sys.argv[2])
PY
}

for lang in $langs; do
  out=$src/app/$lang
  for target in $targets; do
    mkdir -p $out/$target
    case $target in
    iphone)
      d=$(udid $IPHONE); statusbar $d
      want 1 && KN_WAIT=6 $shoot $d $out/iphone/1.png $lang $win/$lang/iphone-bureau.png -screen session
      want 2 && $shoot $d $out/iphone/2.png $lang - -screen add -addMethod 2
      want 3 && KN_WAIT=6 $shoot $d $out/iphone/3.png $lang $win/iphone-jeu-$JEU_IPHONE.png -screen session -demoPad full
      want 4 && KN_WAIT=6 $shoot $d $out/iphone/4.png $lang $win/$lang/iphone-bureau.png -screen bar
      want 5 && KN_DEMO_HZ=120 KN_DEMO_PICTURES=$(pictures $lang) $shoot $d $out/iphone/5.png $lang -
      want 6 && KN_DEMO_HZ=120 KN_DEMO_PICTURES=$(pictures $lang) $shoot $d $out/iphone/6.png $lang - -demoState away
      ;;
    ipad)
      d=$(udid $IPAD); statusbar $d
      export KN_DEMO_HZ=120
      want 1 && KN_WAIT=6 $shoot $d $out/ipad/1.png $lang $win/$lang/ipad-bureau.png -screen session
      want 2 && KN_WAIT=6 $shoot $d $out/ipad/2.png $lang $win/$lang/ipad-document.png -screen session
      want 3 && KN_WAIT=6 $shoot $d $out/ipad/3.png $lang $win/$lang/ipad-dessin.png -screen session
      want 4 && KN_WAIT=6 $shoot $d $out/ipad/4.png $lang $win/$lang/ipad-notes.png -screen session
      want 5 && KN_WAIT=6 $shoot $d $out/ipad/5.png $lang $win/ipad-jeu-$JEU_IPAD.png -screen session
      want 6 && $shoot $d $out/ipad/6.png $lang - -screen settings
      unset KN_DEMO_HZ
      ;;
    tv)
      d=$(udid $TV)
      want 1 && KN_WAIT=6 KN_DEMO_PICTURES=$(pictures $lang) $shoot $d $out/tv/1.png $lang -
      want 2 && KN_WAIT=6 $shoot $d $out/tv/2.png $lang $win/tv-jeu-$JEU_TV.png -screen menu -hdrScreen YES
      want 3 && $shoot $d $out/tv/3.png $lang - -screen gamepads
      want 4 && $shoot $d $out/tv/4.png $lang - -screen add -addMethod 2
      # Le Top Shelf ne se remplit pas en démonstration : à la place, les réglages de l'ordinateur.
      want 5 && $shoot $d $out/tv/5.png $lang - -screen settings
      if want 6; then
        pointer $win/$lang/tv-bureau.png $win/$lang/tv-bureau-pointeur.png
        KN_WAIT=7 $shoot $d $out/tv/6.png $lang $win/$lang/tv-bureau-pointeur.png -screen passage
      fi
      ;;
    esac
  done
done
exit 0
