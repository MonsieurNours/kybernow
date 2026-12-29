import Foundation

var bad = 0
func check(_ ok: Bool, _ what: String) { if !ok { bad += 1; print("ÉCHEC : \(what)") } }

// Reprise des deux anciens choix.
check(PadView.kept(nil, former: .xbox360) == .auto, "« Xbox 360 », d'office avant, devient Auto")
check(PadView.kept(nil, former: .faithful) == .asis, "« Fidèle » reste")
check(PadView.kept(nil, former: nil) == .auto, "rien de gardé : Auto")
check(PadView.kept("xbox", former: .faithful) == .xbox, "la nouvelle clé l'emporte")
check(PadView.kept("autre", former: .faithful) == .asis, "un choix inconnu : l'ancien réglage")
// L'ancienne clé, pour les apps d'avant.
check([PadView.auto, .xbox, .dualsense, .asis].map(\.former) == [.xbox360, .xbox360, .faithful, .faithful], "l'ancienne clé toujours écrite")
check(PadView.asis.shown == .dualsense && PadView.auto.shown == .auto, "« Fidèle » se coche comme DualSense")

// La liste du cœur : avec un « non », et sa raison.
let some = PadSeen.read(#"{"view":"auto","dualsense":true,"pads":[{"id":3,"seen":"dualsense","features":[{"key":"gyroscope","works":true,"why":null},{"key":"adaptiveTriggers","works":false,"why":"computer"}]},{"id":4,"seen":"xbox","features":[{"key":"touchpad","works":false,"why":"xbox"}]}]}"#)
check(some.map(\.id) == [3, 4] && some[0].seen == "dualsense", "deux manettes")
check(some[0].told == [.init(key: "gyroscope", works: true, why: nil), .init(key: "adaptiveTriggers", works: false, why: .computer)], "ce qui marche, et ce que l'ordinateur ne sait pas")
check(some[1].told == [.init(key: "touchpad", works: false, why: .xbox)], "vue en Xbox")
// Ce que voient les jeux, pas le choix : « DualSense » choisi, un PC Windows montre une DualShock 4.
let words = ["gamepadView.seenByGames": "Vue par les jeux", "gamepadView.xbox": "Xbox", "gamepadView.dualsense": "DualSense"]
func detail(_ pad: PadSeen?) -> String { PadSeen.detail("Joueur 1", of: pad, french: true) { words[$0] ?? "absent" } }
let windows = PadSeen.read(#"{"view":"dualsense","dualsense":false,"pads":[{"id":1,"seen":"dualshock4","features":[{"key":"adaptiveTriggers","works":false,"why":"computer"}]}]}"#)
check(detail(windows[0]) == "Joueur 1 · Vue par les jeux\u{202F}: DualShock 4", "DualShock 4 : \(detail(windows[0]))")
check(detail(some[0]).hasSuffix(": DualSense") && detail(some[1]).hasSuffix(": Xbox"), "« Auto » dit ce que voient les jeux")
check(detail(nil) == "Joueur 1", "manette encore inconnue du cœur : sa place seule")
// Une Station qui ne dit rien : on ne promet rien.
let quiet = PadSeen.read(#"{"view":"dualsense","dualsense":null,"pads":[{"id":1,"seen":null,"features":[{"key":"gyroscope","works":false,"why":"computer"}]}]}"#)
check(quiet.count == 1 && quiet[0].told.isEmpty, "Station muette : aucune liste")
check(detail(quiet[0]) == "Joueur 1", "Station muette : sa place seule, sans promesse")
check(PadSeen.read(nil).isEmpty && PadSeen.read("null").isEmpty && PadSeen.read("{").isEmpty, "sans session, ou illisible : rien")

print(bad == 0 ? "pad-seen : tout passe" : "\(bad) échec(s)")
exit(bad == 0 ? 0 : 1)
