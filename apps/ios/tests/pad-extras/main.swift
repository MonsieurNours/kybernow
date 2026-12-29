// Essais de PadTraits.swift (apps/tvos/KyberKitTV), lancés par run.sh.

import Foundation
import GameController

var failures = 0
func check(_ ok: Bool, _ what: String, line: Int = #line) {
    if !ok {
        failures += 1
        print("ÉCHEC (ligne \(line)) : \(what)")
    }
}

// Le pavé tactile des deux manettes Sony, et d'elles seules.
func reads(_ pad: Any.Type) -> Bool { pad is TouchpadGamepad.Type }
check(reads(GCDualSenseGamepad.self), "pavé de la DualSense")
check(reads(GCDualShockGamepad.self), "pavé de la DualShock 4")
check(!reads(GCXboxGamepad.self), "pas de pavé sur une manette Xbox")

// Un effet joué, l'app s'en va puis revient : la manette est rendue, puis reprise.
let first: [UInt8] = [4, 1, 2], second: [UInt8] = [4, 9, 9]
var effect = GameEffect()
check(!effect.leave(), "rien à rendre sans effet")
check(effect.back() == nil, "rien à rejouer sans effet")
check(effect.asked(first, away: false) == first, "joué au premier plan")
check(effect.leave(), "rendue en arrière-plan")
check(!effect.leave(), "une seule fois")
check(effect.back() == first, "rejoué au retour")

// Un effet arrivé en arrière-plan : gardé, joué au retour seulement.
check(effect.leave(), "rendue")
check(effect.asked(second, away: true) == nil, "rien ne part en arrière-plan")
check(!effect.leave(), "la manette n'a rien reçu")
check(effect.back() == second, "le dernier, au retour")

// Fin de session : oublié.
check(effect.end(), "rendue à la fin")
check(effect.back() == nil, "rien d'une session finie")

if failures > 0 {
    print("\(failures) échec(s)")
    exit(1)
}
print("pad-extras : tout passe")
