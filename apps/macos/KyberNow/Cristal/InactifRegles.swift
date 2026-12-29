// « Vous êtes toujours là ? » (docs/sessions-inactives.md) : où prévenir, et
// quand dire que la personne est prévenue. Sans écran ni réseau (essai :
// apps/macos/tests/lend).

import Foundation
import KyberKit

/// L'avis en cours ; redit à chaque signe de vie, il recale son décompte.
struct IdleShown: Equatable {
    let notice: IdleNotice
    /// nil : une vidéo s'enregistre, la fin attend.
    let ends: Date?

    init(_ n: IdleNotice, now: Date = Date()) { (notice, ends) = (n, n.endsIn.map { now.addingTimeInterval(Double($0)) }) }
}

enum IdleRules {
    enum Place: Equatable {
        /// Sur l'image de la session.
        case image
        /// Au-dessus de la session que la personne regarde.
        case other
        /// Une notification, ou une marque sur l'app.
        case system
        /// Il ne se verrait pas : on ne confirme rien, le décompte attend.
        case nowhere
    }

    /// `visible` : le cœur tient la session pour affichée. `seen` : son image l'est
    /// vraiment. `other` : une autre session de l'app est sous les yeux.
    static func place(visible: Bool, seen: Bool, other: Bool) -> Place {
        if visible { return seen ? .image : .nowhere }
        return other ? .other : seen ? .image : .system
    }

    static let warning: TimeInterval = 120
    /// Le compte passe à l'ambre.
    static let late: TimeInterval = 30
}
