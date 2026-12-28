// Ce que l'app sait faire aujourd'hui. Le seul endroit qui le dise : une
// fonction dessinée dans les maquettes de la 0.90 mais pas encore écrite reste
// invisible jusqu'à ce que sa ligne passe à vrai. La vitrine (Debug) les montre
// toutes, pour les comparer aux maquettes.

enum Available {
    #if DEBUG
    /// Posé par la vitrine avant la première vue.
    nonisolated(unsafe) static var everything = false
    #else
    static let everything = false
    #endif

    /// Jeux et apps à l'accueil (fonction 3). Le Mac attend « Tout voir ».
    #if os(iOS)
    static var titles: Bool { true }
    #else
    static var titles: Bool { everything }
    #endif
    /// Réveil demandé à une autre Station (fonction 2).
    static var wakeThroughStation: Bool { everything }
    /// Recherche ⌘K (fonction 11).
    static var palette: Bool { everything }
    /// Cet appareil comme écran en plus (fonction 6).
    static var extraDisplay: Bool { everything }
    /// Continuer sur un autre appareil (fonction 7).
    static var handoff: Bool { everything }
    /// Connexion directe hors de chez soi (fonction 4).
    static var directPath: Bool { everything }
    /// Fin des sessions inactives (fonction 12).
    static var idleEnd: Bool { everything }
    /// L'écran suit la fenêtre (fonction 8).
    static var followsWindow: Bool { everything }
    /// Agrandissement net pour ordinateur (fonction 10).
    static var sharpUpscale: Bool { everything }
    /// Vraie DualSense (fonction 5).
    static var realDualSense: Bool { everything }
}
