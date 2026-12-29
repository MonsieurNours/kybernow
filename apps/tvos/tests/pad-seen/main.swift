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
// Une Station qui ne dit rien : on ne promet rien.
let quiet = PadSeen.read(#"{"view":"dualsense","dualsense":null,"pads":[{"id":1,"seen":null,"features":[{"key":"gyroscope","works":false,"why":"computer"}]}]}"#)
check(quiet.count == 1 && quiet[0].told.isEmpty, "Station muette : aucune liste")
check(PadSeen.read(nil).isEmpty && PadSeen.read("null").isEmpty && PadSeen.read("{").isEmpty, "sans session, ou illisible : rien")

print(bad == 0 ? "pad-seen : tout passe" : "\(bad) échec(s)")
exit(bad == 0 ? 0 : 1)
