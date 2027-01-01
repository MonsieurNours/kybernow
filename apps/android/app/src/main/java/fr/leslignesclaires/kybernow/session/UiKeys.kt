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

/**
 * Avant l'image, après elle, sur une page d'échec : tout va à la page, et B, Retour ou Échap la ferme en se relâchant. Tenus
 * depuis le jeu quand la session s'arrête, ils ne la ferment pas avant qu'on l'ait lue.
 */
fun pageKey(e: KeyEvent, keys: UiKeys, close: () -> Unit, page: (KeyEvent) -> Boolean): Boolean {
    if (!keys.takes(e)) return true
    if (e.keyCode == KeyEvent.KEYCODE_BACK || e.keyCode == KeyEvent.KEYCODE_ESCAPE || e.keyCode == KeyEvent.KEYCODE_BUTTON_B) { if (e.action == KeyEvent.ACTION_UP) close(); return true }
    return page(if (e.keyCode == KeyEvent.KEYCODE_BUTTON_A) KeyEvent(e.action, KeyEvent.KEYCODE_DPAD_CENTER) else e)
}
