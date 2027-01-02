#!/bin/bash
# Les règles de l'écran en plus sur Mac, iPhone et iPad (NearRules.swift), sans
# fenêtre ni Station ; puis ce que seul le code des deux apps dit.
# Les commandes retenues ont leur essai dans ../modifiers (de vrais événements).
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APPS="$HERE/../../.."
tient() { grep -qF -- "$2" "$APPS/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
MAC=macos/KyberNow; IOS=ios/KyberNowIOS; VUES=apple/Cristal/KNNear.swift
for f in $MAC/Near.swift $IOS/Cristal/NearTouch.swift; do
    tient $f "opening: near.center.opening" "$f : la préparation de l'écran ne se voit plus"
    tient $f "near.close(page, memory.gate)" "$f : l'attente ne s'annule plus, ou un double appui l'annule"
    tient $f "auto.panel != nil, opening" "$f : une demande coupe le test Auto"
    tient $f "memory.sees(page, near.center.request)" "$f : la fenêtre se vide pendant qu'elle se referme"
    tient $f "center.onKept = " "$f : « Toujours accepter » n'est plus confirmé"
    tient $f "self?.leave(\$0)" "$f : l'appareil que personne ne regarde se propose encore"
done
tient $MAC/Near.swift "NearSight(NearSight.mac" "Mac verrouillé, fenêtre réduite : l'écran continue"
tient $IOS/Cristal/NearTouch.swift "NearSight(NearSight.touch()" "app en arrière-plan : l'écran continue"
tient $VUES "memory.gate.run { near.answer(a, for: r.id) }" "une réponse vaut pour la demande qui a remplacé celle qu'on lisait"
tient $VUES "gate.run { answer(.no, for: id) }" "fermer la demande répond à un appui parti avant elle"
[ "$(grep -c 'kind: .primary.*answer(.once)' "$APPS/$VUES")" = 2 ] || { echo "ÉCHEC : « Accepter une fois » n'est plus le bouton principal"; exit 1; }
if grep -q "answer(.always).*defaultAction" "$APPS/$VUES"; then echo "ÉCHEC : Entrée accorde pour toujours"; exit 1; fi
tient $MAC/Near.swift "abandon(all: true)" "Mac endormi : un écran s'ouvre au réveil"
tient $MAC/Cristal/SessionNotices.swift "n.id.hasPrefix(\"near.\")" "Mac, en session : une demande montrée en retard répond tout de suite"
tient $IOS/Cristal/Panels.swift "alignment: low ? .bottom : .center)" "la feuille saute au milieu de l'écran en se fermant"
tient $IOS/SessionController.swift "guard revealedAt == nil else { return .none }" "iPhone : plus moyen d'annuler entre l'attente et la première image"
tient $MAC/SessionController.swift "if visible, near != nil { return stir() }" "Mac : un raccourci ouvre une barre invisible sur un écran de plus"
tient $MAC/HomeView.swift "busy: asked || typing)" "Mac : une demande coupe ce que l'on tape"
tient $IOS/Cristal/NearTouch.swift "busy: app.asks" "iPhone : une demande coupe ce que l'on tape"
tient $VUES "{ gate.run(stop) }" "« Arrêter » répond à un appui parti avant lui"
tient $VUES 'gate.show(on ? ["stop"] : [])' "« Arrêter » revenu répond tout de suite"
for f in $MAC/SessionController.swift $IOS/SessionController.swift; do
    n=$(grep -cE "^ +holdInputs\(\)$" "$APPS/$f")
    [ "$n" -ge 2 ] || { echo "ÉCHEC : $f : les commandes ne sont plus retenues avant l'image ou au retrait"; exit 1; }
done
tient ios/KyberKitIOS/StreamView.swift "{ holdsInputs ? nil : attached }" "iPhone : un geste part avant la première image"
tient ios/KyberKitIOS/StreamView.swift "keyboardMouse.held = holdsInputs" "iPad : clavier et souris partent avant la première image"
if grep -nE "attached(\?)?\.(mouse|key|wheel|type|pen)" "$APPS/ios/KyberKitIOS/StreamView.swift" "$APPS/macos/KyberKit/StreamView.swift"; then echo "ÉCHEC : une commande passe à côté de la retenue"; exit 1; fi
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
xcrun swiftc -Onone -swift-version 5 -module-name KyberKit -suppress-warnings -o "$WORK/near" \
    "$HERE/main.swift" "$HERE/stubs.swift" "$APPS/$MAC/NearRules.swift" "$APPS/$MAC/Cristal/ParcoursRegles.swift"
"$WORK/near"
