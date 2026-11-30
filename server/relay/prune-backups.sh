#!/bin/sh
# Rotation des sauvegardes du relais : un compte supprimé doit disparaître des
# sauvegardes sous 30 jours (mentions légales, politique de confidentialité).
#
#   prune-backups.sh DOSSIER             montre ce qui partirait, n'efface rien
#   prune-backups.sh DOSSIER --effacer   efface définitivement
#
# Seuls les fichiers ordinaires nommés data-…-AAAAMMJJ-HHMMSS.tar.gz, posés
# directement dans DOSSIER, sont concernés. L'âge vient de la date du nom (une
# copie change la date du fichier), au jour près : dès 29 jours, pour que le
# passage quotidien tienne les 30 jours. Un .tar.gz au nom sans date est
# signalé, jamais effacé. Aucune sauvegarde n'est gardée d'office, même la dernière.
set -eu
days=29
dir="${1:-}"
mode="${2:-}"
case "$mode" in ''|--effacer) ;; *) echo "option inconnue : $mode" >&2; exit 2 ;; esac
if [ -z "$dir" ] || [ ! -d "$dir" ]; then
  echo "usage : $0 DOSSIER [--effacer]" >&2
  exit 2
fi
limit="$(date -d "$days days ago" +%Y%m%d 2>/dev/null || date -v-"$days"d +%Y%m%d)"
case "$limit" in
  [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]) ;;
  *) echo "date limite illisible" >&2; exit 1 ;;
esac
status=0
for f in "$dir"/*.tar.gz; do
  if [ ! -f "$f" ] || [ -L "$f" ]; then continue; fi
  day="$(printf '%s\n' "${f##*/}" | sed -n 's/^data-.*-\(20[0-9][0-9][01][0-9][0-3][0-9]\)-[0-9]\{6\}\.tar\.gz$/\1/p')"
  if [ -z "$day" ]; then
    echo "nom sans date, à trier à la main : $f" >&2
    status=1
  elif [ "$day" -le "$limit" ]; then
    if [ "$mode" = "--effacer" ]; then
      if rm -f -- "$f"; then echo "$(date '+%F %T') effacée : $f"; else status=1; fi
    else
      echo "partirait : $f"
    fi
  fi
done
exit "$status"
