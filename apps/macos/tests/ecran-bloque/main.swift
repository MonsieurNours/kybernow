// Deux secondes sans image montrée : quand faut-il arrêter, attendre ou redessiner ?
var failures = 0
func expect(_ got: ScreenState.Verdict, _ want: ScreenState.Verdict, _ what: String) {
    if got != want { failures += 1 }
    print("\(got == want ? "ok      " : "ÉCHEC   ")\(what) : \(got)")
}
expect(ScreenState().verdict, .stop, "plein écran, visible, Mac éveillé")
expect(ScreenState(asleep: true).verdict, .wait, "l'écran dort")
expect(ScreenState(locked: true).verdict, .wait, "le Mac est verrouillé")
expect(ScreenState(hidden: true).verdict, .wait, "un autre espace est à l'écran")
expect(ScreenState(moving: true).verdict, .redraw, "la fenêtre passe en plein écran")
expect(ScreenState(fullScreen: false).verdict, .redraw, "dans une fenêtre")
expect(ScreenState(asleep: true, fullScreen: false).verdict, .wait, "dans une fenêtre, l'écran dort")
func locked(_ d: [String: Any]?, _ want: Bool, _ what: String) {
    let got = ScreenState.macLocked(d)
    if got != want { failures += 1 }
    print("\(got == want ? "ok      " : "ÉCHEC   ")\(what) : \(got ? "verrouillé" : "ouvert")")
}
locked(["kCGSSessionOnConsoleKey": true], false, "session à l'écran")
locked(["kCGSSessionOnConsoleKey": true, "CGSSessionScreenIsLocked": true], true, "verrouillage")
locked(["kCGSSessionOnConsoleKey": false], true, "un autre utilisateur est à l'écran")
locked(nil, true, "le système ne répond pas")
// La nuit, l'écran dort : l'app répond « on attend » à chaque fois. Au réveil, tout doit encore veiller.
func check(_ ok: Bool, _ what: String) { if !ok { failures += 1 }; print((ok ? "ok      " : "ÉCHEC   ") + what) }
var w = StuckWatch(), told = 0, logged = 0
for _ in 0..<3600 {
    let a = w.second(rendered: 60, shown: 0)
    if a.tell { told += 1; if a.log { logged += 1 }; w.rearm() }
}
check(told == 1800 && logged == 1, "une heure d'écran endormi : \(told) questions à l'app, \(logged) ligne au journal")
told = 0
for _ in 0..<60 where w.second(rendered: 60, shown: 0).tell { told += 1 }
check(told == 3, "au réveil, un écran bloqué : l'app le sait trois fois (\(told))")
_ = w.second(rendered: 60, shown: 1)
check(!w.second(rendered: 60, shown: 0).tell && w.second(rendered: 60, shown: 0).tell, "une image montrée, puis une nouvelle panne : dite après deux secondes")
var still = StuckWatch()
check((0..<60).allSatisfy { _ in !still.second(rendered: 0, shown: 0).tell }, "un bureau immobile n'est pas une panne")
// Le bloc de cristal, qui ne se dessine que lorsqu'il bouge.
func play(_ seconds: Double, rate: Double, shown: Bool, _ d: inout DrawWatch, from start: Double) -> Double? {
    for i in 0..<Int(seconds * rate) {
        let t = start + Double(i) / rate
        if d.drew(at: t).tell { return t - start }
        if shown { d.seen() }
    }
    return nil
}
var d = DrawWatch()
check(play(60, rate: 160, shown: true, &d, from: 0) == nil, "un bloc affiché ne s'arrête jamais")
let when = play(10, rate: 160, shown: false, &d, from: 60)
check(when.map { $0 > 1.9 && $0 < 3.1 } == true, "plus rien d'affiché : dit en \(when.map { String(format: "%.1f", $0) } ?? "?") s")
var slow = DrawWatch()
check(play(3600, rate: 0.1, shown: true, &slow, from: 0) == nil, "une image toutes les dix secondes, montrée : pas une panne")
// L'écran s'endort pendant la connexion : ses dernières images ne sont pas montrées, puis plus rien ne part jusqu'au réveil.
var wrong = 0
for i in 0..<40 {
    var nap = DrawWatch()
    _ = play(5, rate: 160, shown: true, &nap, from: 0)
    let lost = 0.05 * Double(i)
    let early = play(lost, rate: 160, shown: false, &nap, from: 5) != nil
    if !early, play(5, rate: 160, shown: true, &nap, from: 5 + lost + 600) != nil { wrong += 1 }
}
check(wrong == 0, "l'écran se réveille pendant la connexion : pas une panne (\(wrong) fausses alertes sur 40)")
var dry = DrawWatch()
check(play(10, rate: 1, shown: false, &dry, from: 0) != nil, "l'écran ne rend plus de surface, une demande par seconde : dit aussi")
print(failures == 0 ? "Écran bloqué : tout est juste." : "Écran bloqué : \(failures) échec(s).")
import Foundation
exit(failures == 0 ? 0 : 1)
