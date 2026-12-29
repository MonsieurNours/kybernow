#!/bin/bash
# Vérifie qu'une app d'essai s'ouvre, sans toucher à celle que l'auteur utilise :
# une copie sous un identifiant neuf, terminé par « .essai » (AppSpace.swift :
# sans cette fin, la copie se prendrait pour l'app de tous les jours et
# demanderait sa clé au trousseau). Aucun clic, tout est effacé après.
#   essai-ouvre.sh <app> <capture.png>
set -euo pipefail
APP="$1" PNG="$2"
ID="fr.leslignesclaires.kybernow.ouvre$(date +%s).essai"
WORK="$(mktemp -d)"
clean() {
    pkill -f "$WORK/Ouvre.app/Contents/MacOS" 2>/dev/null || true
    sleep 1
    defaults delete "$ID" 2>/dev/null || true
    while read -r s; do security delete-generic-password -s "$s" >/dev/null 2>&1 || true; done < <(security dump-keychain 2>/dev/null | grep -o "\"${ID}[^\"]*\"" | tr -d '"' | sort -u)
    rm -rf "$WORK" "$HOME/Library/Preferences/$ID.plist" "$HOME/Library/Application Support/$ID" "$HOME/Library/Caches/$ID" "$HOME/Library/Saved Application State/$ID.savedState"
}
trap clean EXIT
ditto "$APP" "$WORK/Ouvre.app"
plutil -replace CFBundleIdentifier -string "$ID" "$WORK/Ouvre.app/Contents/Info.plist"
codesign -s - --force --deep "$WORK/Ouvre.app" 2>/dev/null
open -g -n "$WORK/Ouvre.app"
sleep 10
PID="$(pgrep -f "$WORK/Ouvre.app/Contents/MacOS" | head -1)" || { echo "elle s'est arrêtée" >&2; exit 1; }
WIN="$(swift - "$PID" <<'S'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
let wide = all.first { $0["kCGWindowOwnerPID"] as? Int == pid && (($0["kCGWindowBounds"] as? [String: Any])?["Width"] as? Double ?? 0) > 400 }
if let n = wide?["kCGWindowNumber"] { print(n) }
S
)"
[ -n "$WIN" ] || { echo "aucune fenêtre" >&2; exit 1; }
screencapture -x -o "-l$WIN" "$PNG"
echo "elle s'ouvre (fenêtre $WIN)"
