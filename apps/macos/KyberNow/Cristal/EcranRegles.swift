// « Rien ne s'affiche depuis 2 s » : l'écran est-il vraiment bloqué ? Une image
// écartée est normale quand personne ne peut la voir. Règles seules, sans app :
// tests/ecran-bloque les compile à part.

import CoreGraphics

struct ScreenState: Equatable {
    /// L'écran de la fenêtre dort (veille de l'affichage).
    var asleep = false
    /// Le Mac est verrouillé, ou une autre session d'utilisateur est à l'écran.
    var locked = false
    /// La fenêtre est cachée : autre espace, recouverte, réduite.
    var hidden = false
    /// Elle entre en plein écran ou en sort.
    var moving = false
    var fullScreen = true

    enum Verdict: Equatable {
        /// Personne ne regarde : rien ne change.
        case wait
        /// Dans une fenêtre, ou pendant une transition : l'image est redessinée, comme avant.
        case redraw
        /// Plus d'image vers cet écran, et la fenêtre sort du plein écran.
        case stop
    }

    var verdict: Verdict {
        if asleep || locked || hidden { return .wait }
        return moving || !fullScreen ? .redraw : .stop
    }

    /// Le Mac tel qu'il est : verrouillé, ou pris par un autre utilisateur.
    static func macLocked(_ session: [String: Any]?) -> Bool {
        // Sans réponse du système, on ne sait pas : on n'arrête rien.
        guard let session else { return true }
        return session["CGSSessionScreenIsLocked"] as? Bool == true || session["kCGSSessionOnConsoleKey"] as? Bool == false
    }
}

#if !ECRAN_REGLES_SEULES
import AppKit

extension ScreenState {
    @MainActor static func now(_ window: NSWindow) -> ScreenState {
        ScreenState(asleep: window.screen.flatMap(DisplayInfo.displayID).map { CGDisplayIsAsleep($0) != 0 } ?? true,
                    locked: macLocked(CGSessionCopyCurrentDictionary() as? [String: Any]),
                    hidden: !window.occlusionState.contains(.visible), moving: FullScreenLine.shared.holds(window), fullScreen: window.styleMask.contains(.fullScreen))
    }
}
#endif
