#!/bin/bash
# Règles de session sans interface (iPhone, iPad, Apple TV), sans simulateur :
# veille retenue, perte du premier plan, menu pendant la reconnexion.
set -euo pipefail
# Les avis du moteur (image relancée, débit, HDR, son) : l'iPhone et l'iPad les reçoivent par `wire`, commun avec
# l'Apple TV, et une seule fois ; un second branchement remplacerait le premier.
ROOT_APPS="$(cd "$(dirname "$0")/../../.." && pwd)"
IOS="$ROOT_APPS/ios/KyberNowIOS/SessionController.swift"; COMMUN="$ROOT_APPS/tvos/KyberNowTV/SessionModel.swift"
grep -q "^final class SessionController: SessionModel" "$IOS" && grep -q "wire(engine)" "$IOS" || { echo "ÉCHEC : l'iPhone ne passe plus par wire(engine)"; exit 1; }
sed -n '/func wire(_ engine/,/^    }$/p' "$COMMUN" | grep -q "engine.onNotice = .*self?.notice(" || { echo "ÉCHEC : wire ne branche plus les avis du moteur"; exit 1; }
if grep -q "engine.onNotice" "$IOS"; then echo "ÉCHEC : les avis du moteur sont branchés deux fois"; exit 1; fi
grep -q "if let note = notice" "$ROOT_APPS/ios/KyberNowIOS/Cristal/TouchBoard.swift" || { echo "ÉCHEC : l'avis de la session n'est plus montré"; exit 1; }
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../.."
WORK="$(mktemp -d)"
# Ce que seul le code dit, un contrat par défaut trouvé à la relecture de l'étape 2.
tient() { grep -qF "$2" "$APP/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
tient KyberNowIOS/Cristal/SessionTouchDesk.swift "case .giveBack: openPanel(.end)" "« Rendre l'ordinateur » n'ouvre plus sa question"
tient KyberNowIOS/SessionController.swift "if keep || barOpen, keyboardShown { toggleKeyboard() }" "le clavier de l'écran reste sorti sous une fenêtre"
tient KyberKitIOS/StreamView.swift "if pencilTouch != nil || pencilHovering, let at = pencilAt" "le Pencil reste posé quand une fenêtre s'ouvre"
tient KyberNowIOS/SessionController.swift "streamView.onKeptKey = { [weak self] in self?.stayed() }" "une touche dans le tiroir ne dit plus que l'on est là"
tient KyberNowIOS/Cristal/TouchBoard.swift "session.dialogShown(true)" "la manette ne choisit plus quand la connexion est coupée"
tient KyberNowIOS/SessionController.swift 'case "d": act(.end)' "⌃⌥⌘D part sans prévenir"
tient KyberNowIOS/SessionController.swift "takeLive(old, saved.settings)" "les réglages changés en session ne sont plus pris"
tient KyberKitIOS/StreamView.swift "// Le service neuf ne tient plus rien : la rangée non plus." "Ctrl, Alt et ⊞ restent allumés quand l'ordinateur les a relâchés"
if bash "$APP/scripts/sideload.sh" --team ESSAI --bundle fr.leslignesclaires.kybernow >/dev/null 2>&1 || ! grep -qF 'REPLACE" = 0' "$APP/scripts/sideload.sh"; then
    echo "ÉCHEC : sideload.sh remplace l'app publiée sans qu'on le demande"; exit 1
fi
if ! grep -qF "n'a pas été touchée" "$APP/scripts/sideload.sh" || grep -qE "devicectl device uninstall" "$APP/scripts/sideload.sh"; then
    echo "ÉCHEC : une installation refusée doit s'arrêter là, sans rien retirer"; exit 1
fi
# La session n'écrit jamais sa copie entière : elle écraserait ce que les réglages ont changé.
if grep -nE "store\.update\((self\.)?host\)" "$APP/KyberNowIOS/SessionController.swift" "$APP/KyberNowIOS/Cristal/SessionTouchDesk.swift" "$APP/../tvos/KyberNowTV/SessionModel.swift" "$APP/../tvos/KyberNowTV/SessionController.swift"; then
    echo "ÉCHEC : la session réécrit tout l'ordinateur (passer par commit)"; exit 1
fi
tient KyberNowIOS/Cristal/SettingsDesk.swift "live.settingsReturned(); live.edit(change)" "un réglage changé en session part d'une copie ancienne"
tient KyberNowIOS/Cristal/SettingsDesk.swift "live.settingsReturned(); live.select(p)" "un profil choisi en session ne passe plus par elle"
tient KyberNowIOS/Cristal/Sounds.swift "microphone: app?.session?.micSending ?? false" "un son se joue dans le micro ouvert"
grep -qF 'if physical { (def.off, def.help)' "$APP/../macos/KyberNow/Cristal/ReglagesImage.swift" && grep -qF 'if physical { (hz.off, hz.help)' "$APP/../macos/KyberNow/Cristal/ReglagesImage.swift" || { echo "ÉCHEC : écran virtuel coupé, la définition ou la fréquence le rallument"; exit 1; }
tient KyberNowIOS/Cristal/SessionTouchDesk.swift "facts.definition.refuse(SettingsText.ownDefinition)" "écran virtuel coupé, le panneau de la session le rallume"
tient KyberNowIOS/Cristal/SettingsDesk.swift "d.inSession = app.session?.host.id == host.id" "un réglage qui attend la prochaine session ne le dit plus"
tient KyberNowIOS/SessionController.swift "let expected = LendRules.expected(lend.view, accepted: lendAccepted)" "un prêt qui commence est annoncé comme une prise de main"
if grep -rn "lend\.answer(" "$APP/KyberNowIOS" --include='*.swift' | grep -v "if await lend.answer(q, accept: yes) != nil { lendAccepted = false }"; then echo "ÉCHEC : une réponse à un prêt ne passe plus par answerLoan"; exit 1; fi
# La bienvenue au premier lancement, et la demi-seconde des pages qui arrivent.
for f in KyberNowIOS/Cristal/HomeBoard.swift ../macos/KyberNow/HomeView.swift; do tient $f "s.answersBorrow(c, changed: " "« Emprunter » reste grisé dans le menu d'un ordinateur jamais comparé"; done
tient KyberNowIOS/Cristal/Modele.swift "welcome.showIfNeeded()" "la bienvenue ne s'affiche plus au premier lancement"
tient KyberNowIOS/Cristal/Stage.swift ".environment(\\.listGate, gate)" "la demi-seconde des listes ne protège plus rien"
tient KyberNowIOS/Cristal/Pages.swift "wide: phone) { gate.run(action.run) }" "les boutons d'une page qui arrive répondent tout de suite"
tient KyberNowIOS/Cristal/TouchBoard.swift '{ gate.run { session.end() } }' "« La connexion est coupée » répond tout de suite"
tient KyberNowIOS/SessionController.swift "saved != host else { return }" "un nom ou une couleur changés ne reviennent plus dans la session"
# Le dernier passage : un contrat par écart fermé.
tient ../tvos/KyberNowTV/SessionModel.swift "borrowSource.returning = loan != nil" "« Revenir » ne dit plus que le prêt a fini"
tient KyberNowIOS/SessionController.swift "loanWatch.start(ask: " "« Revenir » reste après la fin du prêt"
tient KyberNowIOS/SessionController.swift "if !menuComesFirst { super.showShortcutsReminder" "deux avis se disputent l'arrivée"
tient KyberNowIOS/SessionController.swift "menuComesFirst = !isVisitor && near == nil && ArrivalNotice.due" "un invité perd le rappel des raccourcis"
tient KyberNowIOS/SessionController.swift "stage?.trouble(quiet: idleEnded != nil || moved != nil || notPassed != nil)" "une session oubliée sonne comme une panne"
tient KyberNowIOS/Cristal/TouchBoard.swift "noticeGate.run(a.run)" "« Accepter » répond à un appui parti avant lui"
tient KyberNowIOS/Cristal/TouchBoard.swift "!shareAnswered.contains(" "une demande répondue reparaît"
tient ../tvos/KyberNowTV/SessionModel.swift "if let last, store.host(host.id) != nil" "la dernière image d'un ordinateur retiré revient"
# L'agrandissement suit l'ordinateur, d'où qu'on change le réglage ; il dit qu'il s'est coupé.
tient KyberNowIOS/SessionController.swift "        followUpscale(engine)" "l'agrandissement n'est plus branché à la session"
tient KyberNowIOS/SessionController.swift 'upscaleWatch = $host.map(\.settings)' "l'agrandissement changé dans les réglages n'atteint plus l'image en cours"
tient KyberNowIOS/SessionController.swift "UIDevice.batteryStateDidChangeNotification" "débranché ou rebranché, l'agrandissement ne suit plus"
tient KyberNowIOS/SessionController.swift "show(notice: UpscaleRule.cutNotice" "l'agrandissement se coupe sans le dire"
tient KyberNowIOS/Cristal/TouchBoard.swift "guard let now else { noticeGate.show([]); return }" "le même avis, revenu, répond tout de suite"
# La raison donnée par le cœur ne se perd pas entre le moteur et la page.
grep -q "over(reason: engine?.endingError)" "$APP/../tvos/KyberNowTV/SessionModel.swift" || { echo "ÉCHEC : la raison d'une fin n'est plus lue"; exit 1; }
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/session-rules" "$HERE/main.swift" "$APP/KyberNowIOS/SessionRules.swift"
"$WORK/session-rules"
