#!/bin/zsh
# Exécute un script PowerShell de ce dossier dans la VM Parallels « Windows 11 »,
# en session utilisateur. Seul ~/Downloads est partagé avec la VM (lecteur Z:) :
# le script y est copié (~/Downloads/kybernow-captures/) avant de tourner.
#   vm.sh display.ps1 [arguments…]
# Les fichiers de assets/ y sont copiés aussi (\\Mac\Home\Downloads\kybernow-captures\assets).
set -e
here=${0:A:h}
drop=$HOME/Downloads/kybernow-captures
mkdir -p $drop
rsync -a $here/assets/ $drop/assets/
# PowerShell 5 lit un .ps1 sans BOM en ANSI : on ajoute la BOM UTF-8.
printf '\xef\xbb\xbf' > $drop/$1 && cat $here/$1 >> $drop/$1
win="\\\\Mac\\Home\\Downloads\\kybernow-captures\\$1"; shift
# prlctl exec échoue parfois (« Invalid argument ») : jusqu'à trois essais.
for i in 1 2 3; do
  prlctl exec "${KN_VM:-Windows 11}" --current-user powershell -NoProfile -ExecutionPolicy Bypass -File "$win" "$@" && exit 0
  sleep 3
done
exit 1
