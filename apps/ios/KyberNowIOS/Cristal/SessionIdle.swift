// « Vous êtes toujours là ? » sur iPhone et iPad (docs/sessions-inactives.md) :
// l'avis d'une session oubliée, deux minutes avant sa fin. L'app cachée, rien
// ne peut prévenir la personne (Link ne demande pas le droit d'envoyer des
// notifications) : on ne le confirme pas, et la session n'est pas fermée.

import KyberKit
import SwiftUI
import UIKit

extension SessionController {
    /// Ce que la Station dit à chaque signe de vie ; nil : quelqu'un est là.
    func idleChanged(_ notice: IdleNotice?) {
        guard phase == .streaming, let notice else { return idleCleared() }
        let fresh = idle?.notice.id != notice.id
        idle = IdleShown(notice)
        watchTouches()
        guard SessionRules.confirmsIdle(background: inBackground, settings: covered) else { return }
        if fresh { UIAccessibility.post(notification: .announcement, argument: notice.title + " " + notice.text) }
        if idleTold == notice.id { confirmIdle(notice.id) }
    }

    /// L'avis est vraiment dessiné.
    func idleDisplayed(_ id: UInt64) {
        guard idle?.notice.id == id else { return }
        idleTold = id
        if SessionRules.confirmsIdle(background: inBackground, settings: covered) { confirmIdle(id) }
    }

    /// « Rester », ou une action que l'ordinateur ne reçoit pas.
    func stay() {
        idleStay()
        idleCleared()
    }

    /// La même, sans avis : une fois toutes les cinq secondes suffit.
    func stayed() {
        if idle != nil { return stay() }
        guard Date().timeIntervalSince(lastStay) > 5 else { return }
        lastStay = Date()
        idleStay()
    }

    func idleCleared() {
        idleTold = nil
        if idle != nil { idle = nil }
    }

    func idleActions(stay title: String, held: Bool) -> [NoticeAction] {
        let stay = NoticeAction("stay", title, primary: true) { [weak self] in self?.stay() }
        if held {
            guard !isVisitor else { return [stay] }
            return [NoticeAction("stop", Ecran.session("stillThere.stopRecording")) { [weak self] in self?.stay(); self?.toggleRecording() }, stay]
        }
        let leave = isBorrower ? LendText.giveBack : isWatching ? Share.watchWord(.stop) : Ecran.session(isGuest ? "leave.leave" : "common.disconnect")
        return [NoticeAction("leave", leave) { [weak self] in
            guard let self else { return }
            if isBorrower { giveBack() } else { end() }
        }, stay]
    }

    /// « Revenir » : la même connexion, refaite.
    func comeBackIdle() {
        let host = host, watched = watchHost, guest = isGuest
        dismissFailure()
        if let watched { AppModel.shared?.watch(watched) } else if guest { AppModel.shared?.join() } else { AppModel.shared?.reconnect(host) }
    }

    /// Tout toucher dans la fenêtre dit que l'on est là : le tiroir, les
    /// panneaux, l'image de qui regarde sans jouer. Rien n'est retenu.
    func watchTouches() {
        guard idleTouch == nil, let window = streamView.window else { return }
        idleTouch = IdleTouch(window) { [weak self] p in
            guard let self else { return }
            // Les boutons de l'avis répondent eux-mêmes.
            if idle != nil, idleRect.contains(p) { return }
            stayed()
        }
    }
}

/// Un doigt se pose quelque part dans la fenêtre : on le sait, sans rien prendre.
final class IdleTouch: UIGestureRecognizer {
    private let touched: (CGPoint) -> Void

    init(_ window: UIWindow, _ touched: @escaping (CGPoint) -> Void) {
        self.touched = touched
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesEnded = false
        window.addGestureRecognizer(self)
    }

    func remove() { view?.removeGestureRecognizer(self) }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        if let t = touches.first { touched(t.location(in: nil)) }
        state = .failed
    }

    override func canPrevent(_ other: UIGestureRecognizer) -> Bool { false }
    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }
}
