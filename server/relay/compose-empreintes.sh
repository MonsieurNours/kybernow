#!/bin/sh
# Écrit compose.sha256 : l'empreinte SHA-256 de chaque version de docker-compose.yml, update.sh
# et lego.sh dans l'historique du dépôt, et de celles de ce dossier. L'image du relais la porte
# (Dockerfile) ; la mise à jour de la nuit (update.sh) ne remplace qu'un fichier dont l'empreinte
# y est (jamais retouché). À relancer après chaque changement de l'un des trois ; cargo test
# vérifie que les versions de ce dossier y sont.
#   sh compose-empreintes.sh
set -eu
cd "$(dirname "$0")"
sum() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum | cut -d ' ' -f 1; else shasum -a 256 | cut -d ' ' -f 1; fi
}
{
  for f in docker-compose.yml update.sh lego.sh; do
    for c in $(git log --format=%H -- "$f"); do
      # Un commit qui a effacé le fichier n'en a pas de version.
      git cat-file -e "$c:server/relay/$f" 2>/dev/null || continue
      git show "$c:server/relay/$f" | sum | sed "s/\$/  $f/"
    done
    sum < "$f" | sed "s/\$/  $f/"
  done
} | sort -u -k 2,2 -k 1,1 > compose.sha256
echo "compose.sha256 : $(wc -l < compose.sha256 | tr -d ' ') empreintes"
