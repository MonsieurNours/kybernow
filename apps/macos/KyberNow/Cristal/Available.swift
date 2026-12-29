// Ce que l'app sait faire aujourd'hui. Le seul endroit qui le dise : une
// fonction dessinée dans les maquettes de la 0.90 mais pas encore écrite reste
// invisible jusqu'à ce que sa ligne passe à vrai. La vitrine (Debug) les montre
// toutes, pour les comparer aux maquettes.

import KyberKit

enum Available {
    #if DEBUG
    /// Posé par la vitrine avant la première vue.
    nonisolated(unsafe) static var everything = false
    /// Vitrine : des planches d'avant la recherche.
    nonisolated(unsafe) static var searching = true
    #else
    static let everything = false
    static let searching = true
    #endif

    /// Jeux et apps à l'accueil (fonction 3). Le Mac attend « Tout voir ».
    #if os(iOS) || os(tvOS)
    static var titles: Bool { true }
    #else
    static var titles: Bool { everything }
    #endif
    /// Recherche ⌘K (fonction 11).
    static var palette: Bool { everything && searching }
    /// Cet appareil comme écran en plus (fonction 6).
    static var extraDisplay: Bool { everything }
    /// Continuer sur un autre appareil (fonction 7).
    static var handoff: Bool { everything }
    /// Connexion directe hors de chez soi (fonction 4).
    static var directPath: Bool { everything }
    /// Fin des sessions inactives (fonction 12).
    static var idleEnd: Bool { everything }
    /// L'écran suit la fenêtre (fonction 8).
    static let followsWindow = true
    /// Agrandissement net pour ordinateur (fonction 10).
    static var sharpUpscale: Bool { everything || Upscaling.available }
    /// Essai d'une manette, touche par touche.
    static var padTest: Bool { everything }
    /// Vraie DualSense (fonction 5).
    static var realDualSense: Bool { everything }
}
