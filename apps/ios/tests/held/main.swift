// Un écran de plus, sur iPhone et iPad (docs/ecran-en-plus.md) : rien ne part
// avant sa première image, ni quand il se retire, et ce qui était tenu se
// relâche. Les vrais gestes de la vue ; rien ne s'affiche.

import UIKit

var failures = 0
func check(_ what: String, _ got: [String], _ want: [String]) {
    let ok = got == want
    print(ok ? "ok   " : "RATÉ ", what, ok ? "" : ": \(got.joined(separator: " ")) ; attendu \(want.joined(separator: " "))")
    if !ok { failures += 1 }
}

/// Un maintien dont l'essai choisit l'état.
final class Hold: UILongPressGestureRecognizer {
    var now = UIGestureRecognizer.State.began
    override var state: UIGestureRecognizer.State { get { now } set {} }
}
final class Pan: UIPanGestureRecognizer {
    override func translation(in view: UIView?) -> CGPoint { CGPoint(x: 0, y: 64) }
}

MainActor.assumeIsolated {
    let view = StreamView(frame: CGRect(x: 0, y: 0, width: 400, height: 200))
    view.directTouch = true
    let input = InputPipeline()
    let hold = Hold(target: nil, action: nil)
    func does(_ name: String, _ g: UIGestureRecognizer) { _ = view.perform(Selector((name + ":")), with: g) }
    /// Tout ce que la personne peut faire ici.
    func all() {
        does("tapped", UITapGestureRecognizer())
        does("twoFingerTapped", UITapGestureRecognizer())
        does("panned", Pan())
        does("scrolled", Pan())
        does("hovered", UIHoverGestureRecognizer())
        hold.now = .began; does("held", hold)
        hold.now = .ended; does("held", hold)
        view.insertText("a")
        view.tap(usage: 0x28)
    }

    view.holdsInputs = true
    view.attach(input: input, hostSize: CGSize(width: 400, height: 200))
    input.sent = []
    all()
    check("avant la première image, rien ne part", input.sent, [])
    check("ni de la manette, du clavier ou de la souris", ["\(GamepadBridge.shared.captured)"], ["true"])

    view.holdsInputs = false
    input.sent = []
    all()
    check("à la première image, tout part", input.sent,
          ["position", "left+", "left-", "right+", "right-", "position", "molette", "position", "position", "left+", "left-", "« a »", "28+", "28-"])
    check("la manette aussi", ["\(GamepadBridge.shared.captured)"], ["false"])

    input.sent = []
    hold.now = .began; does("held", hold)
    view.toggleSticky(0xE0)
    view.holdsInputs = true
    check("au retrait, le glisser et Ctrl se relâchent", input.sent, ["position", "left+", "e0+", "left-", "e0-"])
    check("la rangée de touches aussi", ["\(view.sticky.count)"], ["0"])
    input.sent = []
    hold.now = .ended; does("held", hold)
    all()
    check("puis plus rien ne part", input.sent, [])
}

print(failures == 0 ? "Commandes retenues : tout passe." : "\(failures) essai(s) raté(s).")
exit(failures == 0 ? 0 : 1)
