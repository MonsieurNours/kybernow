// Essais de HomeRules.swift (apps/ios/KyberNowIOS/Cristal), lancés par run.sh.

import Foundation

var failures = 0
func check(_ ok: Bool, _ what: String, line: Int = #line) {
    if !ok {
        failures += 1
        print("ÉCHEC (ligne \(line)) : \(what)")
    }
}

// Une session qui s'arrête toute seule : la page revient, avec sa raison et ses boutons.
var gate = StageGate()
gate.begins()
gate.entered()
check(gate.inside, "dans l'image")
gate.out()
check(!gate.inside, "une panne ou « Annuler » rend la page")

// Le délai d'une ancienne sortie ne rallume pas l'accueil sur une reconnexion.
gate.entered()
let old = gate.leaves()
check(!gate.inside && gate.current(old), "la sortie en cours compte")
gate.begins()
check(!gate.current(old), "une nouvelle session annule le délai d'avant")
gate.entered()
let next = gate.leaves()
check(gate.current(next) && !gate.current(old), "seule la dernière sortie compte")

// L'accueil suit l'état des ordinateurs, sauf pendant une session.
check(HomeRules.redraws(session: false, console: false), "à l'accueil")
check(!HomeRules.redraws(session: true, console: false), "rien ne se redessine en session")
check(!HomeRules.redraws(session: false, console: true), "ni pendant une partie sur console")

// Un titre attend deux minutes, pas plus.
let start = Date(timeIntervalSince1970: 1_000_000)
check(!HomeRules.forgets(since: start, now: start.addingTimeInterval(119)), "il attend encore")
check(HomeRules.forgets(since: start, now: start.addingTimeInterval(121)), "deux minutes : oublié")
check(HomeRules.forgets(since: start, now: start.addingTimeInterval(3600)), "une heure après : jamais de session seule")

// Une réponse qui tarde n'ouvre rien si la personne est partie ailleurs.
let (one, two) = (UUID(), UUID())
let asked = HomePlace(page: "accueil", selected: one, covered: false)
check(asked == HomePlace(page: "accueil", selected: one, covered: false), "restée devant le même ordinateur : la réponse compte")
check(asked != HomePlace(page: "accueil", selected: two, covered: false), "passée à un autre ordinateur")
check(asked != HomePlace(page: "accueil", selected: one, covered: true), "les réglages, une feuille ou un parcours ouverts")
check(asked != HomePlace(page: "mot de passe", selected: one, covered: false), "une autre page")

// Un ordinateur prêté : ses titres restent à voir, aucun ne s'ouvre.
check(HomeRules.showsTitles(available: true, page: true, lent: true, some: true), "la rangée reste")
check(!HomeRules.showsTitles(available: true, page: true, lent: true, some: false), "sans titres, rien sous la page du prêt")
check(HomeRules.showsTitles(available: true, page: true, lent: false, some: true), "tout juste rendu : les titres reviennent sous le message")
check(!HomeRules.showsTitles(available: true, page: true, lent: false, some: false), "rendu, sans titres : rien sous le message")
check(HomeRules.showsTitles(available: true, page: false, lent: false, some: false), "la rangée, sinon")
check(!HomeRules.showsTitles(available: false, page: false, lent: false, some: true), "titres coupés")

// Un ordinateur prêté : ses titres se voient, aucun n'ouvre de session.
check(!HomeRules.touchesTitles(allowed: true, lent: true), "prêté : à voir seulement")
check(!HomeRules.touchesTitles(allowed: false, lent: false), "un partage : à voir seulement")
check(HomeRules.touchesTitles(allowed: true, lent: false), "rendu : ils s'ouvrent")
check(!HomeRules.opensTitle(session: false, console: false, allowed: true, lent: true), "un titre n'ouvre rien")
check(!HomeRules.opensTitle(session: false, console: false, allowed: false, lent: false), "un invité voit sans ouvrir")
check(!HomeRules.opensTitle(session: true, console: false, allowed: true, lent: false), "une session à la fois")
check(HomeRules.opensTitle(session: false, console: false, allowed: true, lent: false), "sinon, il s'ouvre")

// Un titre gardé pendant le réveil : l'ordinateur est relu avant d'ouvrir.
check(HomeRules.opensKept(online: true, session: false, console: false, allowed: true, lent: false), "réveillé et libre : le titre s'ouvre")
check(!HomeRules.opensKept(online: true, session: false, console: false, allowed: true, lent: true), "prêté entre-temps : rien ne le reprend")
check(!HomeRules.opensKept(online: false, session: false, console: false, allowed: true, lent: false), "reparti")
check(!HomeRules.opensKept(online: true, session: true, console: false, allowed: true, lent: false), "une session ouverte entre-temps")

// Le titre choisi, dit pendant la session.
var steps = TitleSteps()
let (opening, launcher, failed) = (TitleSteps.Step(text: "Ouverture", problem: false), TitleSteps.Step(text: "Steam", problem: false), TitleSteps.Step(text: "Raté", problem: true))
steps.now(opening); steps.now(launcher)
check(steps.take(picture: false) == nil, "avant l'image, l'avis attend")
check(steps.take(picture: true) == launcher, "à l'image, la dernière étape seulement")
steps.now(launcher)
check(steps.take(picture: true) == nil, "la même étape n'est pas dite deux fois")
steps.now(failed)
check(steps.take(picture: true) == failed, "une étape de plus se dit")
steps.now(opening); steps.now(nil)
check(steps.take(picture: true) == nil, "ouvert avant son tour : plus rien à dire")

// Le même ordinateur, publié par iCloud avec un autre mot de passe.
do {
    var access = ["salon": "celui d'ici"], refuses = Set<String>()
    func arrives(_ name: String, _ password: String?) -> Bool {
        HomeRules.fromCloud(known: access[name] == nil ? nil : name, password: password, refused: { refuses.contains($0) },
                            add: { access[name] = $0 }, renew: { access[$0] = $1 })
    }
    check(arrives("salon", "un ancien") && access == ["salon": "celui d'ici"], "l'accès qui marche reste")
    check(arrives("salon", nil) && access == ["salon": "celui d'ici"], "même sans mot de passe dans iCloud")
    refuses = ["salon"]
    check(arrives("salon", nil) && access["salon"] == "celui d'ici", "refusé, mais rien de mieux dans iCloud")
    check(arrives("salon", "le nouveau") && access == ["salon": "le nouveau"], "refusé : celui d'iCloud le remplace, sans deuxième ordinateur")
    check(arrives("bureau", "le sien") && access["bureau"] == "le sien", "inconnu : il arrive")
    check(!arrives("atelier", nil) && access["atelier"] == nil, "inconnu et sans mot de passe : il n'arrive pas")
}

// Un ordinateur trouvé sur le réseau disparaît : la place ne revient pas au premier.
check(HomeRules.index(["a", "b", "c"], selected: "b", last: 0) == 1, "celui qui est choisi")
check(HomeRules.index(["a", "b"], selected: "c", last: 2) == 1, "le dernier disparaît : son voisin")
check(HomeRules.index(["a", "c"], selected: "b", last: 1) == 1, "au milieu : même place")
check(HomeRules.index(["a", "b"], selected: nil, last: 1) == 0, "rien de choisi : le premier")
check(HomeRules.index([String](), selected: "a", last: 3) == 0, "plus personne")

// Couché : la session ou la partie décide.
check(HomeRules.locksLandscape(session: false, console: true) == nil, "une partie garde son verrou")
check(HomeRules.locksLandscape(session: true, console: false) == nil, "la manette à l'écran garde son verrou")
check(HomeRules.locksLandscape(session: false, console: false) == false, "à l'accueil, comme on le tient")

if failures > 0 {
    print("\(failures) échec(s)")
    exit(1)
}
