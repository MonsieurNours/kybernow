#!/bin/zsh
# Une capture brute de KyberNow Link en mode démonstration, dans un simulateur.
#   shoot.sh <simulateur> <fichier.png> <fr|en> [image du bureau|-] [arguments de l'app…]
# L'image du bureau (PNG) remplace la mire de la session (app/DemoFrame.swift).
# Attente avant la capture : KN_WAIT secondes (4 par défaut). KN_DEMO_HZ=120 : écran ProMotion.
set -euo pipefail
sim=$1 out=$2 lang=$3 frame=$4; shift 4
bundle=fr.leslignesclaires.kybernow
case $lang in fr) langs='(fr)' locale=fr_FR ;; en) langs='(en)' locale=en_US ;; esac
xcrun simctl terminate $sim $bundle 2>/dev/null || true
mkdir -p ${out:h}
if [[ $frame != - ]]; then export SIMCTL_CHILD_KN_DEMO_FRAME=${frame:A}; else unset SIMCTL_CHILD_KN_DEMO_FRAME; fi
export SIMCTL_CHILD_KN_DEMO_HZ=${KN_DEMO_HZ:-}
# Décodage HEVC des vrais appareils (le simulateur n'en a pas).
export SIMCTL_CHILD_KN_DEMO_HEVC=1
# Images des ordinateurs de l'accueil : <nom de l'ordinateur>.jpg dans KN_DEMO_PICTURES.
export SIMCTL_CHILD_KN_DEMO_PICTURES=${KN_DEMO_PICTURES:+${KN_DEMO_PICTURES:A}}
xcrun simctl launch $sim $bundle -AppleLanguages $langs -AppleLocale $locale \
  -demo YES -skipLaunch YES "$@" >/dev/null
sleep ${KN_WAIT:-4}
# Barre d'état d'Apple (iPhone, iPad), reposée juste avant la capture : 9:41, batterie pleine.
xcrun simctl status_bar $sim override --time "9:41" --batteryState discharging --batteryLevel 100 \
  --wifiBars 3 --cellularMode active --cellularBars 4 --operatorName " " >/dev/null 2>&1 || true
sleep 1
xcrun simctl io $sim screenshot --type=png $out >/dev/null 2>&1
print -- "$out $(sips -g pixelWidth -g pixelHeight $out | awk '/pixel/{printf "%s ", $2}')"
