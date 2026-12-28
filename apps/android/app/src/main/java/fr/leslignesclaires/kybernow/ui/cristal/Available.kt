package fr.leslignesclaires.kybernow.ui.cristal

import fr.leslignesclaires.kybernow.BuildConfig

/**
 * Ce que l'app sait faire aujourd'hui. Le seul endroit qui le dise : une fonction dessinée dans les maquettes de la 0.90
 * mais pas encore écrite reste invisible jusqu'à ce que sa ligne passe à vrai. La vitrine (version Debug) les montre
 * toutes, pour les comparer aux maquettes.
 */
object Available {
    /** Posé par la vitrine avant la première vue ; sans effet dans une version livrée. */
    var everything = false
        set(v) { field = v && BuildConfig.DEBUG }

    /** Jeux et apps à l'accueil (fonction 3). */
    val titles get() = everything
    /** Réveil demandé à une autre Station (fonction 2). */
    val wakeThroughStation get() = everything
    /** Cet appareil comme écran en plus (fonction 6). */
    val extraDisplay get() = everything
    /** Continuer sur un autre appareil (fonction 7). */
    val handoff get() = everything
    /** Connexion directe hors de chez soi (fonction 4). */
    val directPath get() = everything
    /** Fin des sessions inactives (fonction 12). */
    val idleEnd get() = everything
    /** Agrandissement net (fonction 10). */
    val sharpUpscale get() = everything
    /** Vraie DualSense (fonction 5). */
    val realDualSense get() = everything
}
