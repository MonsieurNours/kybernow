#!/bin/bash
# Refuse une app ou un dossier de bibliothèques Mac qui a besoin d'un fichier du
# poste où il a été construit (Homebrew, /usr/local, un dossier personnel) : sur
# un autre Mac, il manquerait.
#     scripts/dependances-mac.sh <app ou dossier> …
# Un seul otool pour tous les fichiers. L'identité d'une bibliothèque (sa première
# ligne) n'est pas une dépendance.
set -euo pipefail
[ $# -gt 0 ] || { echo "usage : scripts/dependances-mac.sh <app ou dossier> …" >&2; exit 2; }
LIST="$(mktemp)"
trap 'rm -f "$LIST"' EXIT
for d in "$@"; do
    [ -e "$d" ] || { echo "Introuvable : $d" >&2; exit 2; }
    find "$d" -type f \( -name '*.dylib' -o -perm +111 -o -path '*.framework/*' \) -print0 >> "$LIST"
done
[ -s "$LIST" ] || { echo "Aucun programme ni bibliothèque dans : $*" >&2; exit 2; }
# Les fichiers qui ne sont pas des programmes (scripts, textes) sont dits par otool, puis ignorés.
FOUND="$(xargs -0 otool -L < "$LIST" 2>/dev/null | awk '
    /^[^\t].*:$/ { file = $0; sub(/( \(architecture [^)]*\))?:$/, "", file); n = split(file, p, "/"); base = p[n]; next }
    /^\t(\/opt\/|\/usr\/local\/|\/Users\/|\/private\/|\/Volumes\/|\/tmp\/)/ {
        dep = $0; sub(/^\t/, "", dep); sub(/ \(compatibility.*$/, "", dep)
        m = split(dep, q, "/")
        if (q[m] != base) print "  " base " a besoin de " dep
    }' | sort -u)"
if [ -n "$FOUND" ]; then
    echo "error: dépendance absente d'un autre Mac :" >&2
    echo "$FOUND" >&2
    exit 1
fi
echo "Aucune dépendance propre à ce poste."
