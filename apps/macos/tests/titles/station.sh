#!/bin/bash
# Du titre choisi à la demande reçue par une fausse Station, sans rien afficher.
#   apps/macos/tests/titles/station.sh <dossier Build/Products/Debug de l'app Mac>
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; APP="$HERE/../../KyberNow/Cristal"; KIT="$(cd "${1:?dossier Build/Products/Debug}" && pwd)"
WORK="$(mktemp -d)"; PID=""
trap '[ -n "$PID" ] && kill "$PID" 2>/dev/null; rm -rf "$WORK"' EXIT
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$WORK/k.pem" -out "$WORK/c.pem" -days 2 -subj /CN=127.0.0.1 -addext subjectAltName=IP:127.0.0.1 2>/dev/null
LIBS="$(ls -d "$KIT"/*.app/Contents/Frameworks | head -1)"
xcrun swiftc -D DEBUG -parse-as-library -swift-version 5 -suppress-warnings -target arm64-apple-macos15.0 -F "$KIT" -F "$LIBS" -framework KyberKit -Xlinker -rpath -Xlinker "$KIT" -Xlinker -rpath -Xlinker "$LIBS" \
    -o "$WORK/essai" "$HERE/enchainement.swift" "$APP/Titles.swift" "$APP/TitresMac.swift" "$APP/TitresRegles.swift"
echo normal > "$WORK/mode"
python3 "$HERE/station.py" "$WORK" > "$WORK/recu" 2>&1 & PID=$!
sleep 2
HOME="$WORK" CFFIXED_USER_HOME="$WORK" "$WORK/essai" "$WORK" || { cat "$WORK/recu"; exit 1; }
