package fr.leslignesclaires.kybernow.vitrine

import androidx.compose.runtime.Composable

/** Chaque écran du catalogue que l'app sait montrer : son identifiant, et la vraie vue dans cet état. */
object VitrineScreens {
    private class Entry(val wait: Long, val show: @Composable (Shot, VitrineData.Lang) -> Unit)
    private val all = HashMap<String, Entry>()

    /** [wait] : le temps que le bloc charge ses textures et que les vues se posent. */
    fun add(id: String, wait: Long = 450, show: @Composable (Shot, VitrineData.Lang) -> Unit) { all[id] = Entry(wait, show) }

    init { phoneScreens() }

    fun knows(id: String) = id in all
    fun wait(id: String) = all.getValue(id).wait

    @Composable
    fun Show(s: Shot, d: VitrineData.Lang) = all.getValue(s.screen).show(s, d)
}
