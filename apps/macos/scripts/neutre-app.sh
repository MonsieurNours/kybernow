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
for f in "$MAIN" "$KIT"; do
    [ -f "$f" ] || { echo "Introuvable : $f" >&2; exit 1; }
    if [ -n "$SYMBOLS" ]; then
        mkdir -p "$SYMBOLS"
        rm -rf "$SYMBOLS/$(basename "$f").dSYM"
        dsymutil "$f" -o "$SYMBOLS/$(basename "$f").dSYM"
        # Sans le même numéro, ils ne liraient aucun rapport.
        [ "$(dwarfdump --uuid "$f" | awk '{print $2}' | sort)" = "$(dwarfdump --uuid "$SYMBOLS/$(basename "$f").dSYM" | awk '{print $2}' | sort)" ] || { echo "Symboles d'une autre construction : $(basename "$f")" >&2; exit 1; }
    fi
    if ! said="$(strip -S "$f" 2>&1)"; then echo "strip : $said" >&2; exit 1; fi
done
"$ROOT/scripts/chemins-neutres.py" "$MAIN" "$KIT"
