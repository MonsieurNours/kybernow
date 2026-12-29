package fr.leslignesclaires.kybernow.vitrine

import androidx.compose.runtime.Composable

/** Chaque écran du catalogue que l'app sait montrer : son identifiant, et la vraie vue dans cet état. */
object VitrineScreens {
    /** Le bloc de l'écran montré : la photographie attend qu'il se soit dessiné, puis tu. */
    @Volatile var drawn = 0L
    @Volatile var expected = false
    fun follow(v: fr.leslignesclaires.kybernow.block.CrystalBlockView) {
        // Le bloc de l'écran d'avant peut encore dessiner : seul le dernier compte.
        val mine = ++turn
        expected = true
        v.onFrame = { if (turn == mine) drawn = System.nanoTime() }
    }
    @Volatile private var turn = 0
    fun settled() = !expected || drawn != 0L && System.nanoTime() - drawn > 250_000_000L

    private class Entry(val wait: Long, val show: @Composable (Shot, VitrineData.Lang) -> Unit)
    private val all = HashMap<String, Entry>()

    /** [wait] : le temps que le bloc charge ses textures et que les vues se posent. */
    fun add(id: String, wait: Long = 250, show: @Composable (Shot, VitrineData.Lang) -> Unit) { all[id] = Entry(wait, show) }

    init { phoneScreens(); tvScreens(); journeyScreens(); wideScreens(); sessionScreens(); settingsScreens(); startScreens() }

    fun knows(id: String) = id in all
    fun wait(id: String) = all.getValue(id).wait

    @Composable
    fun Show(s: Shot, d: VitrineData.Lang) = all.getValue(s.screen).show(s, d)
}
