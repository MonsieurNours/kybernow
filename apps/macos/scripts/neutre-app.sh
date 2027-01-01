#!/bin/bash
# L'app construite, avant sa signature finale : plus de chemin de ce poste dans ce que nous compilons ici.
#   apps/macos/scripts/neutre-app.sh <app> [dossier des symboles]
#
# Le programme et KyberKit gardent une table de débogage, qui nomme chaque fichier objet par son chemin.
# Elle part avec les symboles (.dSYM), gardés à côté pour lire les rapports de plantage ; puis
# scripts/chemins-neutres.py masque ce qui resterait. Les bibliothèques de Vendor le sont déjà
# (embed-kyber.sh). Les signatures du programme et de KyberKit ne valent plus : à refaire ensuite.
set -euo pipefail
APP="${1:?usage : neutre-app.sh <app> [dossier des symboles]}"
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SYMBOLS="${2:-}"
MAIN="$APP/Contents/MacOS/$(/usr/libexec/PlistBuddy -c "Print :CFBundleExecutable" "$APP/Contents/Info.plist")"
KIT="$APP/Contents/Frameworks/KyberKit.framework/Versions/A/KyberKit"
uuids() { dwarfdump --uuid "$1" 2> /dev/null | awk '{print $2}' | sort; }
# Des symboles de cette construction-là, et pas un dossier vide.
bons() { [ -d "$2" ] && [ -n "$(uuids "$1")" ] && [ "$(uuids "$1")" = "$(uuids "$2")" ] && otool -l "$2/Contents/Resources/DWARF/"* | grep -q __debug_info; }
for f in "$MAIN" "$KIT"; do
    [ -f "$f" ] || { echo "Introuvable : $f" >&2; exit 1; }
    if [ -n "$SYMBOLS" ]; then
        d="$SYMBOLS/$(basename "$f").dSYM"
        # Xcode ne relie pas un programme inchangé : sa table est partie la fois d'avant, ses symboles sont déjà là.
        if ! bons "$f" "$d"; then
            # À côté d'abord : d'anciens symboles ne partent que remplacés.
            neuf="$SYMBOLS/neuf/$(basename "$d")"
            rm -rf "$SYMBOLS/neuf"
            mkdir -p "$SYMBOLS/neuf"
            said="$(dsymutil "$f" -o "$neuf" 2>&1)" || { rm -rf "$SYMBOLS/neuf"; echo "dsymutil : $said" >&2; exit 1; }
            if ! bons "$f" "$neuf"; then
                rm -rf "$SYMBOLS/neuf"
                echo "error: pas de symboles pour $(basename "$f") : sa table de débogage est déjà partie. Supprimez-le de la construction, puis recommencez. $said" >&2
                exit 1
            fi
            rm -rf "$d"
            mv "$neuf" "$d"
            rmdir "$SYMBOLS/neuf"
        fi
    fi
    if ! said="$(strip -S "$f" 2>&1)"; then echo "strip : $said" >&2; exit 1; fi
done
"$ROOT/scripts/chemins-neutres.py" "$MAIN" "$KIT"
