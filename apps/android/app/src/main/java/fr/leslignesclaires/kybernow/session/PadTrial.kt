package fr.leslignesclaires.kybernow.session

import android.content.Context

/**
 * Comparer sur place, en pleine partie et en aveugle, ce qui peut gêner une manette sans fil (APK d'essai seulement,
 * jamais livré) : quatre côtés, A à D, avec ou sans le Wi-Fi en faible latence, avec ou sans vibrations. « Essai » du
 * menu passe au suivant ; l'appareil tire au sort une fois pour toutes ce que cache chaque lettre, et seul le journal le
 * dit.
 */
data class PadTrial(val letter: String, val wifiLock: Boolean, val rumble: Boolean) {
    override fun toString() = "essai $letter (Wi-Fi faible latence ${if (wifiLock) "permis" else "coupé"}, vibrations ${if (rumble) "permises" else "coupées"})"

    companion object {
        private val SIDES = listOf(true to true, false to true, true to false, false to false)

        /** Les quatre côtés de cet appareil, vide hors d'un APK d'essai ([build] : `BuildConfig.TRIAL`). */
        fun of(context: Context, build: String): List<PadTrial> {
            if (build.isEmpty()) return emptyList()
            val prefs = context.getSharedPreferences("essai-manettes", Context.MODE_PRIVATE)
            val order = prefs.getString("ordre", null) ?: SIDES.indices.shuffled().joinToString("").also { prefs.edit().putString("ordre", it).apply() }
            return sides(order)
        }

        fun sides(order: String) = order.mapIndexed { i, c -> SIDES[c.digitToInt()].let { (lock, rumble) -> PadTrial("ABCD"[i].toString(), lock, rumble) } }
    }
}
