#!/bin/bash
# « Manette vue par les jeux » sur l'Apple TV : l'ancien choix repris, l'ancienne
# clé toujours écrite, la liste du cœur lue telle quelle (KyberNow/Cristal/PadSeen.swift,
# KyberNow/Model.swift), et le choix donné au cœur au départ et en session.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; APPS="$HERE/../../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
type_of() { awk -v start="enum $1:" 'index($0, start) { on = 1 } on { print } on && /^}/ { exit }' "$2"; }
{ echo "import Foundation"; type_of GamepadChoice "$APPS/macos/KyberNow/Model.swift"; type_of PadView "$APPS/macos/KyberNow/Model.swift"; } > "$WORK/types.swift"
tient() { grep -qF "$2" "$APPS/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
tient macos/KyberNow/Model.swift "padView = PadView.kept(" "le choix gardé n'est plus relu"
tient tvos/KyberNowTV/SessionModel.swift "params.padView = settings.padView.rawValue" "le choix n'est pas donné au départ de la session"
tient tvos/KyberNowTV/Cristal/SessionDeskTV.swift "engine?.setPadView(view.rawValue)" "le choix ne change pas en session"
tient tvos/KyberNowTV/SessionController.swift "engine?.setPadView(saved.settings.padView.rawValue)" "le choix changé dans les réglages ouverts en session n'est pas pris"
tient macos/KyberKit/SessionEngine.swift "kn_session_set_pad_view(s, p.padView)" "le moteur n'annonce pas le choix au départ"
xcrun swiftc -swift-version 5 -suppress-warnings -o "$WORK/pads" "$HERE/main.swift" "$WORK/types.swift" "$APPS/macos/KyberNow/Cristal/PadSeen.swift"
"$WORK/pads"
