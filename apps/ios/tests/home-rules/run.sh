#!/bin/bash
# Règles de l'accueil de l'iPhone et de l'iPad, sans simulateur : un essai par
# défaut trouvé à la relecture.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/home-rules" "$HERE/main.swift" "$APP/KyberNowIOS/Cristal/HomeRules.swift"
"$WORK/home-rules"
# Ce que seul le code dit : l'accueil écoute ses ordinateurs, et retirer passe toujours par la question.
grep -q "store.objectWillChange.sink" "$APP/KyberNowIOS/AppModel.swift" || { echo "ÉCHEC : l'accueil ne suit plus l'état des ordinateurs"; exit 1; }
if grep -rn "removeBorrowed(" "$APP/KyberNowIOS" --include='*.swift' | grep -v "func removeBorrowed\|case let .borrowed(c): removeBorrowed"; then
    echo "ÉCHEC : un ordinateur d'ami est retiré sans question"; exit 1
fi
# Une attente finie n'ouvre rien toute seule : chaque réponse qui ouvre une session vérifie où l'on est.
suit() { grep -A"$3" -F "$2" "$1" | grep -qF "$4" || { echo "ÉCHEC : ${1##*/}, après « $2 », rien ne vérifie « $4 »"; exit 1; }; }
MAC="$APP/../macos/KyberNow"
suit "$APP/KyberNowIOS/Cristal/Pages.swift" "await app.store.replacePassword" 3 "app.homePage == .password(host.id)"
suit "$MAC/Cristal/HomePages.swift" "await app.store.replacePassword" 3 "app.homePage == .password(host.id)"
suit "$MAC/Cristal/PretDialogues.swift" "await app.borrowed.check(" 3 "asked.current(mine)"
suit "$MAC/Cristal/PretDialogues.swift" "try await app.borrowed.add(" 2 "asked.current(mine)"
suit "$APP/KyberNowIOS/AppModel.swift" "await accounts.beforeSession" 3 "place == from"
suit "$APP/KyberNowIOS/Cristal/Modele.swift" "for: .milliseconds(900)" 2 "place == from"
suit "$MAC/PlayStation.swift" "let ready = await wake(" 4 "still?() != false"
grep -B3 -F "play(c, app: app, remote: remote)" "$MAC/PlayStation.swift" | grep -qF "still?() != false" || { echo "ÉCHEC : une console jointe de loin ouvre la partie sans vérifier où l'on est"; exit 1; }
grep -qF "playstation.staying = " "$APP/KyberNowIOS/AppModel.swift" && grep -qF "playstation.mayOpen = " "$APP/KyberNowIOS/AppModel.swift" || { echo "ÉCHEC : l'iPhone ne dit plus où l'on est à ses consoles"; exit 1; }
# Un titre gardé pendant le réveil : l'ordinateur relu, puis la règle, puis seulement la session.
for f in "$APP/KyberNowIOS/Cristal/Modele.swift" "$APP/../tvos/KyberNowTV/Cristal/Modele.swift"; do
    suit "$f" "for: .milliseconds(900)" 4 "await store.refresh(host)"
    suit "$f" "await store.refresh(host)" 2 "HomeRules.opensKept("
done
TV="$APP/../tvos/KyberNowTV/AppModel.swift"
grep -qF "playstation.staying = " "$TV" && grep -qF "playstation.mayOpen = { [weak self] in self?.session == nil && self?.consoleSession == nil }" "$TV" || { echo "ÉCHEC : l'Apple TV ouvre une partie par-dessus une session"; exit 1; }
grep -qF "covered: screen != .home || homeCovered)" "$TV" && grep -qF "private var covered: Bool { app.homeCovered }" "$APP/../tvos/KyberNowTV/Cristal/Home.swift" || { echo "ÉCHEC : une question ouverte à l'accueil de l'Apple TV ne compte plus"; exit 1; }
# Le dernier passage : un contrat par écart fermé.
grep -qF 'maxWidth: 576 * u, alignment: center ? .center : .leading' "$APP/KyberNowIOS/Cristal/TouchLend.swift" || { echo "ÉCHEC : téléphone couché, le texte du prêt est centré dans une page calée à gauche"; exit 1; }
tient() { grep -qF "$2" "$APP/KyberNowIOS/$1" || { echo "ÉCHEC : $3"; exit 1; }; }
tient Cristal/TouchLend.swift "initial: true) { _, now in gate.show(now) }" "un double appui sur « Reprendre » coupe l'ami"
for f in HomePhone HomeTablet; do tient Cristal/$f.swift 'Ecran.link("titles.prete")' "les titres d'un ordinateur prêté ne disent plus pourquoi"; done
tient Cristal/TouchLend.swift "app.titlesLent(id) { app.panel = nil }" "« Tout voir » reste ouvert pendant un prêt"
tient AppModel.swift "store.same(c.consoleFingerprint) == nil" "iCloud ajoute deux fois le même ordinateur"
tient AppModel.swift "HomeRules.fromCloud(known: store.host(c.id) ?? store.same(c.consoleFingerprint)" "l'ordinateur d'iCloud déjà là est ajouté de nouveau"
tient AppModel.swift "refused: { store.status[\$0.id]?.problem == .passwordRefused }" "iCloud remplace un accès qui marche"
tient Cristal/Pages.swift "app.homePage == .password(host.id), app.journey.page == nil" "un mot de passe accepté ferme un parcours"
suit "$APP/KyberNowIOS/Cristal/Pages.swift" "await app.store.replacePassword" 1 "checking = false"
tient Cristal/Pages.swift "layout: layout, keys: false)" "Entrée choisit « Je l'ai réinstallé »"
tient Cristal/Stage.swift "!stage.homeShown || stage.launching" "⌘N agit pendant le départ"
tient Cristal/Stage.swift "if stage.launching { Color.clear.contentShape(Rectangle()).onTapGesture { stage.skip() }" "un appui pendant le départ touche l'accueil"
echo "home-rules : tout est bon"
