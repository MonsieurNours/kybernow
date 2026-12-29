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
    /** En session : couper le son sur cet appareil seulement. */
    val muteHere get() = everything
    /** En session : passer à un autre ordinateur, le réveiller. */
    val otherComputers get() = everything
    /** Garder ou non la dernière image d'un ordinateur. */
    val keepPicture get() = everything
    /** Texte net (4:4:4) au choix, à part du profil. */
    val sharpText get() = everything
    /** En session : tous les réglages de l'ordinateur. */
    val settingsInSession get() = everything
    /** En session : alléger l'image d'un geste, quand le réseau ralentit. */
    val lighten get() = everything
    /** En session : couper les vibrations de toutes les manettes. */
    val rumbleSwitch get() = everything
    /** Vraie DualSense (fonction 5). */
    val realDualSense get() = everything
}
