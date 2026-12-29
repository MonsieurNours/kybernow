// Essai de « Manette vue par les jeux » (Cristal/ManetteRegles.swift), lancé par run.sh.

import Foundation

var failures = 0
func check(_ ok: Bool, _ what: String, line: Int = #line) {
    if !ok { failures += 1; print("ÉCHEC (ligne \(line)) : \(what)") }
}

// Les deux anciens choix, repris une fois.
check(PadView.kept(nil, formerXbox: true) == .auto, "« Xbox 360 » était d'office : Auto")
check(PadView.kept(nil, formerXbox: false) == .asis, "« Fidèle » était un choix : gardé")
check(PadView.asis.shown == .dualsense, "« Fidèle » se coche comme DualSense")
check(PadView.choices.map(\.rawValue) == ["auto", "dualsense", "xbox"], "trois choix, sans l'ancien")
// La clé gardée l'emporte, même si une app d'avant a l'autre avis ; inconnue, l'ancien réglage.
check(PadView.kept("xbox", formerXbox: false) == .xbox, "la nouvelle clé d'abord")
check(PadView.kept("futur", formerXbox: false) == .asis, "une clé d'une version suivante")
// Ce qu'une app d'avant lit.
check(PadView.allCases.filter(\.formerXbox) == [.auto, .xbox], "Auto et Xbox : « Xbox 360 » ; DualSense et l'ancien : « Fidèle »")

// La liste vient du cœur, avec ses « non ».
let told = PadReading.read(#"{"view":"auto","dualsense":false,"pads":[{"id":3,"seen":"dualshock4","features":[{"key":"gyroscope","works":true,"why":null},{"key":"adaptiveTriggers","works":false,"why":"computer"}]},{"id":4,"seen":"xbox","features":[{"key":"touchpad","works":false,"why":"xbox"}]}]}"#)
check(told?.pad(3)?.told.map(\.works) == [true, false], "ce qui marche et ce qui ne marche pas")
check(told?.pad(3)?.told.last?.why == "computer", "l'ordinateur ne sait pas")
check(told?.pad(4)?.told.first?.why == "xbox", "vue comme une Xbox")
check(told?.pad(9) == nil && told?.pad(nil) == nil, "une manette que le cœur ne connaît pas")
// Une Station d'avant ne dit rien : rien n'est promis, même si la manette a tout.
let silent = PadReading.read(#"{"view":"auto","dualsense":null,"pads":[{"id":1,"seen":null,"features":[{"key":"gyroscope","works":true,"why":null}]}]}"#)
check(silent?.pad(1) != nil && silent?.pad(1)?.told.isEmpty == true, "Station muette : aucune promesse")
check(PadReading.read(nil) == nil && PadReading.read("{}") == nil, "sans session, rien")

print(failures == 0 ? "pad-view : tout est bon" : "pad-view : \(failures) échec(s)")
exit(failures == 0 ? 0 : 1)
