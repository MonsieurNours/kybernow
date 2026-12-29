// Essai de « Manette vue par les jeux » sur Mac (Cristal/ManettePaires.swift, et la reprise des
// anciens choix dans ce que l'app garde), lancé par run.sh. Aucune manette, aucune session.
import Foundation

var failures = 0
func check(_ ok: Bool, _ what: String) {
    if !ok { failures += 1 }
    print((ok ? "ok      " : "ÉCHEC   ") + what)
}

func pad(_ id: Int, _ seen: String?, _ keys: [(String, Bool, String?)]) -> String {
    let f = keys.map { #"{"key":"\#($0.0)","works":\#($0.1),"why":\#($0.2.map { "\"\($0)\"" } ?? "null")}"# }.joined(separator: ",")
    return #"{"id":\#(id),"seen":\#(seen.map { "\"\($0)\"" } ?? "null"),"features":[\#(f)]}"#
}
func read(_ pads: String...) -> PadReading { PadReading.read(#"{"view":"auto","dualsense":true,"pads":[\#(pads.joined(separator: ","))]}"#)! }
let triggers = ("adaptiveTriggers", true, nil as String?), touch = ("touchpad", true, nil as String?)

// Une manette de chaque genre : chacune a sa liste, quel que soit l'ordre du cœur.
let mixed = read(pad(7, "xbox", []), pad(8, "dualsense", [touch, triggers]), pad(9, "dualshock4", [touch]))
check(mixed.paired([.dualsense, .dualshock, .other]).map { $0?.id } == [8, 9, 7], "une DualSense, une DualShock 4, une Xbox : chacune la sienne")
// Un « non » du cœur reste un « non ».
let refused = read(pad(1, "dualshock4", [touch, ("adaptiveTriggers", false, "computer")]))
check(refused.paired([.dualsense])[0]?.told.map(\.works) == [true, false], "gâchettes refusées par l'ordinateur : dites en « non »")
check(refused.paired([.dualsense])[0]?.told.last?.why == "computer", "avec la raison")
// Une Station d'avant ne dit rien.
check(read(pad(1, nil, [touch, triggers])).paired([.dualsense])[0]?.told.isEmpty == true, "Station muette : rien n'est promis")
// Le compte ne tombe pas juste : rien, plutôt que la liste d'une autre.
check(mixed.paired([.dualsense, .dualsense]).allSatisfy { $0 == nil }, "deux DualSense ici, une seule au cœur : rien à dire encore")
check(read().paired([.other]) == [nil], "le cœur n'en a aucune")
// Deux pareilles : dans l'ordre.
check(read(pad(3, "dualsense", [triggers]), pad(4, "dualsense", [triggers])).paired([.dualsense, .dualsense]).map { $0?.id } == [3, 4], "deux DualSense : dans leur ordre")

print(failures == 0 ? "Manette vue par les jeux : tout est juste." : "Manette vue par les jeux : \(failures) échec(s).")
exit(failures == 0 ? 0 : 1)
