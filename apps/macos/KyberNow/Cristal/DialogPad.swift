// La manette devant une fenêtre centrale (« La connexion est coupée »,
// « Reprendre la main ») : la session du cœur ne lit plus rien, l'app la lit
// elle-même par GameController le temps que la fenêtre est là. La croix ou le
// stick gauche va d'un bouton à l'autre, A choisit.

import GameController
import KyberKit

@MainActor
final class DialogPad {
    static var connected: Bool { GCController.controllers().contains { $0.extendedGamepad != nil } }

    private let onKey: (PadKey) -> Void
    private var timer: Timer?
    /// Ce qui est enfoncé : seul un nouvel appui compte, pas un bouton encore tenu du jeu.
    private var held: Set<PadKey>?

    init(onKey: @escaping (PadKey) -> Void) {
        self.onKey = onKey
        timer = Timer.scheduledTimer(withTimeInterval: 1 / 60, repeats: true) { [weak self] _ in MainActor.assumeIsolated { self?.read() } }
    }

    func stop() { timer?.invalidate(); timer = nil }

    private func read() {
        var now: Set<PadKey> = []
        for pad in GCController.controllers().compactMap(\.extendedGamepad) {
            let x = pad.leftThumbstick.xAxis.value, y = pad.leftThumbstick.yAxis.value
            if pad.dpad.left.isPressed || x < -0.6 { now.insert(.left) }
            if pad.dpad.right.isPressed || x > 0.6 { now.insert(.right) }
            if pad.dpad.up.isPressed || y > 0.6 { now.insert(.up) }
            if pad.dpad.down.isPressed || y < -0.6 { now.insert(.down) }
            if pad.buttonA.isPressed { now.insert(.accept) }
        }
        let fresh = held.map { now.subtracting($0) } ?? []
        held = now
        // Une seule à la fois : le choix d'abord.
        if let key = [.accept, .left, .right, .up, .down].first(where: fresh.contains) { onKey(key) }
    }
}
