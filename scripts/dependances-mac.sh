#!/bin/bash
# Refuse une app ou un dossier de bibliothèques Mac qui garde un chemin du poste où
# il a été construit (Homebrew, /usr/local, un dossier personnel) :
#   - une dépendance : sur un autre Mac, le fichier manquerait ;
#   - une identité ou un dossier de recherche : le chemin, avec le nom du compte,
#     partirait dans l'app publiée ;
#   - le dossier personnel de ce poste, n'importe où dans un fichier (messages d'erreur du
#     code compilé) : scripts/chemins-neutres.py le masque avant la signature.
#     scripts/dependances-mac.sh <app ou dossier> …
# Un otool pour tous les fichiers, un autre pour leurs dossiers de recherche.
set -euo pipefail
[ $# -gt 0 ] || { echo "usage : scripts/dependances-mac.sh <app ou dossier> …" >&2; exit 2; }
LIST="$(mktemp)"
trap 'rm -f "$LIST"' EXIT
for d in "$@"; do
    [ -e "$d" ] || { echo "Introuvable : $d" >&2; exit 2; }
    find "$d" -type f \( -name '*.dylib' -o -perm +111 -o -path '*.framework/*' \) -print0 >> "$LIST"
done
[ -s "$LIST" ] || { echo "Aucun programme ni bibliothèque dans : $*" >&2; exit 2; }
# Les identités d'abord (otool -D), puis ce dont chacun a besoin (otool -L). Les fichiers qui ne
# sont pas des programmes (scripts, textes) sont dits par otool, puis ignorés.
FOUND="$(xargs -0 otool -L < "$LIST" 2>/dev/null | awk '
    FNR == NR { if (/:$/) { f = $0; sub(/( \(architecture [^)]*\))?:$/, "", f) } else known[f] = $0; next }
    /^[^\t].*:$/ { file = $0; sub(/( \(architecture [^)]*\))?:$/, "", file); n = split(file, p, "/"); base = p[n]; next }
    /^\t(\/opt\/|\/usr\/local\/|\/Users\/|\/private\/|\/Volumes\/|\/tmp\/)/ {
        dep = $0; sub(/^\t/, "", dep); sub(/ \(compatibility.*$/, "", dep)
        print "  " base (known[file] == dep ? " porte comme identité " : " a besoin de ") dep
    }' <(xargs -0 otool -D < "$LIST" 2>/dev/null) - | sort -u)"
PATHS="$(xargs -0 otool -l < "$LIST" 2>/dev/null | awk '
    /^[^ \t].*:$/ { file = $0; sub(/( \(architecture [^)]*\))?:$/, "", file); n = split(file, p, "/"); base = p[n]; next }
    /cmd LC_RPATH/ { wait = 1; next }
    wait && /^ +path / { wait = 0; r = $0; sub(/^ +path /, "", r); sub(/ \(offset.*$/, "", r); if (r ~ /^\/(opt|usr\/local|Users|private|Volumes|tmp)\//) print "  " base " cherche ses bibliothèques dans " r }' | sort -u)"
FOUND="$(printf '%s\n%s\n' "$FOUND" "$PATHS" | sed '/^$/d')"
# N'importe quel fichier, programme ou non (le module web aussi). `grep -rl` : un seul programme.
NAMED="$(LC_ALL=C /usr/bin/grep -rlF "$HOME/" "$@" 2>/dev/null | sed 's|.*/||; s|^|  |; s|$| nomme le dossier personnel de ce poste|' | sort -u || true)"
FOUND="$(printf '%s\n%s\n' "$FOUND" "$NAMED" | sed '/^$/d')"
if [ -n "$FOUND" ]; then
    echo "error: chemin du poste de construction dans ce qui sera publié :" >&2
    echo "$FOUND" >&2
    exit 1
fi
echo "Aucun chemin propre à ce poste."
