package fr.leslignesclaires.kybernow.session

import android.view.KeyEvent

/**
 * Les touches que l'interface a vues s'enfoncer. Tenue dans le jeu quand une question arrive, une touche se répète : Android en
 * fait de nouveaux appuis, et son relâchement choisirait. Elle ne compte qu'une fois relâchée, puis appuyée de nouveau.
 */
class UiKeys {
    private val down = HashSet<Pair<Int, Int>>()

    /** Cet événement est-il pour l'interface ? */
    fun takes(e: KeyEvent): Boolean {
        val k = e.deviceId to e.keyCode
        if (e.action != KeyEvent.ACTION_DOWN) return down.remove(k)
        return if (e.repeatCount == 0) { down += k; true } else k in down
    }

    /** Un nouvel appui : on ne sait plus rien de l'ancien, resté en route si une fenêtre s'est fermée entre-temps. */
    fun pressed(e: KeyEvent) { if (e.action == KeyEvent.ACTION_DOWN && e.repeatCount == 0) down -= e.deviceId to e.keyCode }
}
