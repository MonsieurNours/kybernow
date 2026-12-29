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
print(failures == 0 ? "Écran bloqué : tout est juste." : "Écran bloqué : \(failures) échec(s).")
import Foundation
exit(failures == 0 ? 0 : 1)
