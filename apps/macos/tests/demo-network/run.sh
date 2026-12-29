#!/bin/bash
# Une démonstration (`-demo YES`) et la vitrine n'ouvrent aucune connexion.
#   1. le code : tout appel du cœur ou du système qui sort de l'appareil passe
#      par RealNetwork (KyberKit, commun au Mac, à l'iPhone, à l'iPad et à l'Apple TV) ;
#   2. la découverte reste éteinte en démonstration, et marche sans elle ;
#   3. avec une app Debug en argument : lancée en démonstration, elle n'ouvre aucun socket.
# Rien n'est envoyé, rien à construire avant (sauf pour 3).
#   run.sh [chemin/de/l'app.app]
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../../.." && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
python3 "$HERE/appels.py" "$ROOT"
xcrun swiftc -Onone -swift-version 5 -D DEBUG -module-name KyberKit -suppress-warnings -o "$WORK/demo" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$HERE/../../KyberNow/Discovery.swift" "$HERE/../../KyberKit/RealNetwork.swift"
"$WORK/demo"
[ $# -gt 0 ] || exit 0
BIN="$1/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$1/Contents/Info.plist")"
"$BIN" -demo YES -demoWelcome 3 >/dev/null 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null; rm -rf "$WORK"' EXIT
for _ in $(seq 24); do
    sleep 0.5
    kill -0 $PID 2>/dev/null || { echo "ÉCHEC   l'app s'est arrêtée"; exit 1; }
    if S="$(lsof -nP -i -a -p $PID 2>/dev/null | tail -n +2)" && [ -n "$S" ]; then echo "ÉCHEC   l'app en démonstration ouvre : $S"; exit 1; fi
done
echo "ok      l'app en démonstration n'ouvre aucun socket en 12 s"
