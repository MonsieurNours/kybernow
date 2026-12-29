#!/bin/bash
# « Manette vue par les jeux », sans simulateur ni manette : reprise des anciens
# choix, liste du cœur, choix donné au départ et à chaque changement.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$HERE/../../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/pad-view" "$HERE/main.swift" "$APPS/macos/KyberNow/Cristal/ManetteRegles.swift"
"$WORK/pad-view"
# Ce que seul le code dit.
tient() { grep -qF "$2" "$APPS/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
tient macos/KyberKit/SessionEngine.swift "kn_session_set_pad_view(s, p.padView)" "le choix n'est pas donné au départ"
for f in tvos/KyberNowTV/SessionModel.swift macos/KyberNow/SessionController.swift; do tient $f "params.padView = settings.padView.rawValue" "$f part toujours en « Auto »"; done
tient ios/KyberNowIOS/Cristal/SessionTouchDesk.swift "if host.settings.padView != pads { padViewChanged() }" "changé dans le tiroir, le choix attend la prochaine session"
tient ios/KyberNowIOS/SessionController.swift "if new.padView != old.padView { padViewChanged() }" "changé dans les réglages, le choix attend la prochaine session"
tient ios/KyberNowIOS/Cristal/SessionTouchDesk.swift "engine?.setPadView(host.settings.padView.rawValue)" "le cœur n'apprend pas le changement"
tient macos/KyberNow/Model.swift "padView = .kept(" "l'ancien réglage n'est plus repris"
tient macos/KyberNow/Model.swift "if gamepad != former { gamepad = former }" "l'ancienne clé n'est plus écrite"
tient tvos/KyberNowTV/SessionController.swift "if saved.settings.padView != old.padView { padViewChanged() }" "Apple TV : changé dans les réglages, le choix attend la prochaine session"
tient tvos/KyberNowTV/Cristal/SessionDeskTV.swift "edit(live: false) { \$0.padView = view }" "Apple TV : le panneau Commandes ne change plus le choix"
if sed -n '/^extension ControlsFacts.Pad/,/^}/p' "$APPS/macos/KyberNow/Cristal/SessionPanels.swift" | grep "let what" | grep -q "view.shown"; then echo "ÉCHEC : le choix est donné pour ce que les jeux voient"; exit 1; fi
if grep -rn "startedXbox" "$APPS/ios/KyberNowIOS"; then echo "ÉCHEC : le choix attend encore la prochaine connexion"; exit 1; fi
