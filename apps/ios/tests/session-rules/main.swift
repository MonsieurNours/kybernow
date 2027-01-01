// Essais de SessionRules.swift (apps/ios/KyberNowIOS), lancés par run.sh.

import Foundation

var failures = 0
func check(_ ok: Bool, _ what: String, line: Int = #line) {
    if !ok {
        failures += 1
        print("ÉCHEC (ligne \(line)) : \(what)")
    }
}

let alive: [SessionStep] = [.preparing, .connecting, .starting, .streaming, .reconnecting]
let over: [SessionStep] = [.ending, .ended, .failed]

// Veille : retenue de la préparation à la fin, reconnexion comprise (IOS-04).
for s in alive { check(SessionRules.keepsAwake(s), "veille retenue en \(s)") }
for s in over { check(!SessionRules.keepsAwake(s), "veille rendue en \(s)") }

// Premier plan perdu : tout est relâché à toute étape vivante (IOS-16).
for s in alive { check(SessionRules.reactsToBackground(s), "arrière-plan traité en \(s)") }
for s in over { check(!SessionRules.reactsToBackground(s), "arrière-plan ignoré en \(s)") }

// Apple TV : le menu s'ouvre pendant l'image et pendant la reconnexion (TVOS-02).
check(SessionRules.opensMenu(.streaming), "menu pendant l'image")
check(SessionRules.opensMenu(.reconnecting), "menu pendant la reconnexion")
for s: SessionStep in [.preparing, .connecting, .starting, .ending, .ended, .failed] {
    check(!SessionRules.opensMenu(s), "pas de menu en \(s)")
}
// … et Retour revient à l'app pendant la reconnexion (la télécommande n'est au jeu que pendant l'image).
check(SessionRules.gameOwnsRemote(.streaming), "télécommande au jeu pendant l'image")
check(!SessionRules.gameOwnsRemote(.reconnecting), "Retour à l'app pendant la reconnexion")

// Agrandissement : seule la personne, en le rallumant, efface une coupure automatique.
check(SessionRules.upscaleAgain(was: false, now: true) && SessionRules.upscaleAgain(was: nil, now: true), "rallumé par la personne")
for (was, now) in [(Bool?.none, Bool?.none), (true, true), (true, false), (nil, false), (true, nil)] {
    check(!SessionRules.upscaleAgain(was: was, now: now), "de \(String(describing: was)) à \(String(describing: now)) : une coupure tient")
}

// Une fenêtre devant l'image garde le clavier, la souris et la manette.
check(!SessionRules.keepsInputs(drawer: false, shortcuts: false, settings: false, external: false), "l'image seule : tout va au jeu")
check(SessionRules.keepsInputs(drawer: true, shortcuts: false, settings: false, external: false), "le tiroir garde tout")
check(!SessionRules.keepsInputs(drawer: true, shortcuts: false, settings: false, external: true), "sur un écran externe, le tiroir ne couvre rien")
for external in [false, true] {
    check(SessionRules.keepsInputs(drawer: false, shortcuts: true, settings: false, external: external), "la liste des raccourcis garde tout")
    check(SessionRules.keepsInputs(drawer: false, shortcuts: false, settings: true, external: external), "les réglages gardent tout")
}

// Partir : la question d'abord, si cela arrête autre chose.
check(SessionRules.asksBeforeLeaving(borrower: true, guest: false, recording: false, guests: 0), "un ami : rendre, ou seulement se déconnecter")
check(SessionRules.asksBeforeLeaving(borrower: false, guest: false, recording: true, guests: 0), "un enregistrement en cours")
check(SessionRules.asksBeforeLeaving(borrower: false, guest: false, recording: false, guests: 1), "un invité est là")
check(!SessionRules.asksBeforeLeaving(borrower: false, guest: false, recording: false, guests: 0), "rien à arrêter : on part")
check(!SessionRules.asksBeforeLeaving(borrower: false, guest: true, recording: true, guests: 2), "un invité n'arrête rien")

// « Vous êtes toujours là ? » : lu seulement s'il se voit.
check(SessionRules.confirmsIdle(background: false, settings: false), "sur l'image")
check(!SessionRules.confirmsIdle(background: true, settings: false), "app cachée")
check(!SessionRules.confirmsIdle(background: false, settings: true), "derrière les réglages")

// HDR : jamais montré allumé s'il n'est pas dans l'image.
let asked = Date(timeIntervalSince1970: 1_000)
check(SessionRules.showsHDR(wanted: true, active: true, asked: nil), "voulu et là")
check(!SessionRules.showsHDR(wanted: true, active: false, asked: nil), "voulu, pas là")
check(!SessionRules.showsHDR(wanted: false, active: true, asked: nil), "coupé, pas encore parti")
check(SessionRules.showsHDR(wanted: true, active: false, asked: asked, now: asked.addingTimeInterval(3)), "demandé à l'instant : l'image repart")
check(!SessionRules.showsHDR(wanted: true, active: false, asked: asked, now: asked.addingTimeInterval(9)), "demandé, jamais venu")

// Plusieurs sessions retiennent la veille : elle revient quand la dernière la rend.
final class Owner {}
let a = Owner(), b = Owner()
var holds = WakeHolds()
check(!holds.held, "rien de retenu au départ")
check(holds.set(ObjectIdentifier(a), true), "a retient")
check(holds.set(ObjectIdentifier(b), true), "b retient")
check(holds.set(ObjectIdentifier(a), false), "b retient encore quand a rend")
check(holds.set(ObjectIdentifier(a), false), "rendre deux fois ne change rien")
check(!holds.set(ObjectIdentifier(b), false), "plus rien quand b rend")
check(!holds.held, "veille rendue")

// La fin : le cœur dit « fin en cours » avec sa raison, puis « terminée ». Chaque cas
// rejoue les deux ; seule la première compte.
func ends(from: SessionStep = .streaming, idle: String? = nil, share: String? = nil, lend: String? = nil, reason: String? = nil,
          givingBack: Bool = false, visitor: Bool = false, comesBack: Bool = false) -> [SessionFate] {
    var stage = from, seen: [SessionFate] = []
    for step in 0 ..< 2 {
        guard let e = SessionFate.decide(stage, idle: idle, share: share, lend: lend, reason: reason, givingBack: givingBack, visitor: visitor, comesBack: comesBack) else { continue }
        check(step == 0, "la fin est décidée dès « fin en cours »")
        seen.append(e)
        stage = e == .leave || e == .stopped ? .ending : .failed
    }
    return seen
}
for s in alive { check(ends(from: s, reason: "réseau perdu") == [.fail("réseau perdu")], "la vraie raison en \(s), une seule fois") }
check(ends(reason: "L'accès hors de chez vous est coupé.") == [.fail("L'accès hors de chez vous est coupé.")], "refus du relais")
check(ends() == [.elsewhere], "sans raison ni demande d'ici : Admin ou un autre appareil")
check(ends(reason: "") == [.elsewhere], "une raison vide n'en est pas une")
check(ends(givingBack: true, visitor: true) == [.leave], "ordinateur rendu : l'accueil, sans page d'échec")
check(ends(lend: "Vous avez rendu l'ordinateur.", givingBack: true, visitor: true) == [.fail("Vous avez rendu l'ordinateur.")], "rendu depuis le lanceur : dit")
check(ends(lend: "Le prêt est terminé.", reason: "autre", visitor: true) == [.fail("Le prêt est terminé.")], "la fin du prêt passe avant la raison du cœur")
check(ends(visitor: true, comesBack: true) == [.lost], "prêt coupé sans raison : on peut revenir")
check(ends(share: "Sam a arrêté le partage.", reason: "autre", visitor: true) == [.fail("Sam a arrêté le partage.")], "fin du partage")
check(ends(reason: "réseau perdu", visitor: true) == [.fail("réseau perdu")], "un invité coupé sait pourquoi")
check(ends(visitor: true) == [.stopped], "un invité : jamais « un autre appareil a pris la main »")
check(ends(idle: "Fermée faute d'activité.", reason: "autre") == [.fail("Fermée faute d'activité.")], "session oubliée")
for s in over { check(ends(from: s, reason: "trop tard").isEmpty, "quittée ici, plus rien à dire en \(s)") }

// À la télé, « − » et « + » du débit : des crans ronds, dans les bornes, et l'aller-retour revient au départ.
let rates = 5 ... 500
check([5, 19, 20, 72, 99, 100, 290, 300, 480].map { BitrateSteps.next(from: $0, by: 1, in: rates) } == [6, 20, 25, 75, 100, 110, 300, 350, 500], "débit : un cran de plus")
check([5, 6, 20, 25, 72, 100, 110, 300, 350, 500].map { BitrateSteps.next(from: $0, by: -1, in: rates) } == [5, 5, 19, 20, 70, 95, 100, 290, 300, 450], "débit : un cran de moins")
for v in stride(from: 20, through: 95, by: 5) { check(BitrateSteps.next(from: BitrateSteps.next(from: v, by: 1, in: rates), by: -1, in: rates) == v, "débit : \(v) retrouvé") }

// Les réglages ouverts pendant la session : ce que l'on y change reste, quoi que la session écrive ensuite.
struct Ordi: Equatable { var nom = "PC", teinte = "spectre", profil = "jeu", hdr = true, manette = false, derniere = 0 }
var liste: Ordi? = Ordi(), session = Ordi()
func ecrit(_ change: (inout Ordi) -> Void) {
    change(&session)
    if let n = SessionRules.committed(change, on: liste) { liste = n }
}
liste!.nom = "PC du salon"
liste!.teinte = "glacier"
liste!.profil = "bureau"
ecrit { $0.hdr = false }
check(liste == Ordi(nom: "PC du salon", teinte: "glacier", profil: "bureau", hdr: false), "un réglage de la session garde le nom, la couleur et le profil changés")
ecrit { $0.manette.toggle() }
ecrit { $0.derniere = 42 }
check(liste == Ordi(nom: "PC du salon", teinte: "glacier", profil: "bureau", hdr: false, manette: true, derniere: 42), "la fin de session aussi")
liste = nil
ecrit { $0.derniere = 43 }
check(liste == nil, "un ordinateur retiré pendant la session ne revient pas")

// « Le réseau ralentit » : trois secondes sous les deux tiers, une fois toutes les dix minutes.
do {
    let t0 = Date(timeIntervalSince1970: 1_000_000)
    func at(_ s: Double) -> Date { t0.addingTimeInterval(s) }
    var n = WeakNetwork()
    check(!n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(0)), "pas à la première seconde")
    check(!n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(2)), "ni avant trois secondes")
    check(!n.tells(wanted: 100, aimed: 80, byNetwork: true, free: true, now: at(3)), "remonté entre-temps : rien")
    check(!n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(4)), "le compte repart")
    check(!n.tells(wanted: 100, aimed: 50, byNetwork: true, free: false, now: at(8)), "un autre avis se lit : il attend")
    check(n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(9)), "puis il se dit")
    check(!n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(300)), "pas deux fois en dix minutes")
    check(n.tells(wanted: 100, aimed: 50, byNetwork: true, free: true, now: at(620)), "de nouveau ensuite")
    var e = WeakNetwork()
    _ = e.tells(wanted: 100, aimed: 50, byNetwork: false, free: true, now: at(0))
    check(!e.tells(wanted: 100, aimed: 50, byNetwork: false, free: true, now: at(9)), "l'encodeur, pas le réseau : rien")
}

if failures == 0 {
    print("session-rules : tout est bon")
} else {
    print("session-rules : \(failures) échec(s)")
    exit(1)
}
