#!/bin/bash
# Essai de l'image en direct sur l'accueil (KyberNow/LiveLook.swift, commun au Mac, à l'iPhone et à l'iPad) :
# quand elle se demande, se refuse, s'arrête et reprend. Rien ne s'affiche, rien ne sort sur le réseau.
#   run.sh [un autre LiveLook.swift]
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$HERE/../../.."
# Ce que l'essai ne voit pas : les branchements des apps.
tient() { grep -qF "$2" "$APPS/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
tient ios/KyberNowIOS/Cristal/Stage.swift "!app.asks && app.panel == nil && app.settingsPage == nil ? board.host?.id : nil" "un menu ouvert arrête l'image, et perd « Accepter une fois »"
tient macos/KyberNow/Near.swift "live.affordable = { NetworkLink.shared.online && !NetworkLink.shared.expensive }" "sur Mac, un partage de connexion paie l'image en direct"
tient ios/KyberNowIOS/Cristal/NearTouch.swift "live.affordable = { [weak app] in app?.onMobileData == false }" "l'image en direct passe en données mobiles"
tient macos/KyberNow/Cristal/SessionNear.swift "&& !live && able ? s.id.map" "« Voir en direct » s'offre de loin, ou pendant qu'on regarde"
tient macos/KyberNow/Cristal/SessionDeskView.swift "watchers: watcherNames" "la barre du Mac cache l'œil"
tient ios/KyberNowIOS/Cristal/SessionTouchDesk.swift "watchers: watcherNames" "le tiroir cache l'œil"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -target "$(uname -m)-apple-macos14.0" -module-name KyberKit -suppress-warnings -o "$WORK/live" \
    "$HERE/main.swift" "$HERE/stubs.swift" "${1:-$APPS/macos/KyberNow/LiveLook.swift}"
"$WORK/live"
