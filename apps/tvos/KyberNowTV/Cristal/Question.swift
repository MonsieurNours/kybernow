// Une question avant de retirer, de se déconnecter ou d'interrompre quelqu'un :
// la fenêtre du système, qui garde toutes les touches. Elle s'ouvre avec le
// focus sur « Annuler », jamais sur l'action ; Retour répond « Annuler ».

import SwiftUI
import UIKit

struct TVQuestion {
    let id: String
    let title: String
    var message: String?
    /// Le bouton qui agit.
    let action: String
    let cancel: String
    /// Vrai : l'action ; faux : annulée.
    let answer: (Bool) -> Void
}

extension View {
    func tvAsk(_ question: TVQuestion?) -> some View { background(TVAsker(question: question).allowsHitTesting(false).accessibilityHidden(true)) }
}

/// Une question est posée, ou un mot de passe se tape : ce qui arrive d'un ordinateur attend.
@MainActor
final class TVBusy: ObservableObject {
    static let shared = TVBusy()
    @Published private(set) var open: Set<String> = []
    /// Au tour suivant : une vue le dit pendant sa mise à jour.
    nonisolated func set(_ id: String, _ on: Bool) {
        DispatchQueue.main.async { MainActor.assumeIsolated { if on { self.open.insert(id) } else { self.open.remove(id) } } }
    }
}

/// SwiftUI ne sait pas dire, sur tvOS, quel bouton a le focus à l'ouverture.
private struct TVAsker: UIViewControllerRepresentable {
    let question: TVQuestion?

    final class Holder {
        var shown: (id: String, alert: UIAlertController)? { didSet { TVBusy.shared.set("question \(ObjectIdentifier(self))", shown != nil) } }
    }
    func makeCoordinator() -> Holder { Holder() }
    func makeUIViewController(context: Context) -> UIViewController {
        let c = UIViewController()
        c.view.backgroundColor = .clear
        c.view.isUserInteractionEnabled = false
        return c
    }

    func updateUIViewController(_ controller: UIViewController, context: Context) {
        let holder = context.coordinator
        guard holder.shown?.id != question?.id else { return }
        if let old = holder.shown {
            holder.shown = nil
            old.alert.dismiss(animated: true)
        }
        guard let q = question else { return }
        let alert = UIAlertController(title: q.title, message: q.message, preferredStyle: .alert)
        let no = UIAlertAction(title: q.cancel, style: .cancel) { _ in holder.shown = nil; q.answer(false) }
        alert.addAction(UIAlertAction(title: q.action, style: .destructive) { _ in holder.shown = nil; q.answer(true) })
        alert.addAction(no)
        alert.preferredAction = no
        holder.shown = (q.id, alert)
        // Pas pendant la mise à jour de la vue, ni sur une fenêtre qui se ferme.
        DispatchQueue.main.async {
            guard holder.shown?.alert === alert, var top = controller.view.window?.rootViewController else { return }
            while let next = top.presentedViewController, !next.isBeingDismissed { top = next }
            top.present(alert, animated: true)
        }
    }

    static func dismantleUIViewController(_ controller: UIViewController, coordinator: Holder) {
        coordinator.shown?.alert.dismiss(animated: false)
        coordinator.shown = nil
    }
}
