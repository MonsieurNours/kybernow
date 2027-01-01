// Un stick corrigé le reste au lancement suivant, sans rouvrir la page
// « Manettes » (docs/manettes.md). Deux lancements de suite : le premier garde,
// le second ne fait que ce que l'app fait en s'ouvrant (`Core.install`).
import CKyberNow
import Foundation

func corrected() -> Bool {
    // La manette arrive par le lecteur du cœur, comme sur Mac : rien ne passe par `PadSticks`.
    kn_sticks_plug(7, 0x054C, 0x0CE6, "DualSense")
    defer { kn_sticks_unplug(7) }
    var x: Int16 = 4_587, y: Int16 = -2_457
    kn_sticks_correct(7, false, &x, &y)
    return x == 0 && y == 0
}

switch CommandLine.arguments.dropFirst().first {
case "garde":
    UserDefaults.standard.removeObject(forKey: "padSticks")
    Core.install()
    guard !corrected() else { print("ÉCHEC : corrigé avant tout réglage"); exit(1) }
    kn_sticks_plug(7, 0x054C, 0x0CE6, "DualSense")
    PadSticks.set(7, .left, 18)
    UserDefaults.standard.synchronize()
case "relance":
    Core.install()
    let ok = corrected()
    UserDefaults.standard.removeObject(forKey: "padSticks")
    print(ok ? "sticks : la correction vaut dès le lancement" : "ÉCHEC : la correction attend l'ouverture de la page")
    exit(ok ? 0 : 1)
default: exit(2)
}
