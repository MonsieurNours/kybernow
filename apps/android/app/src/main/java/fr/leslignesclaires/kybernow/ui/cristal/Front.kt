package fr.leslignesclaires.kybernow.ui.cristal

import androidx.compose.animation.core.Easing
import androidx.compose.runtime.Immutable
import fr.leslignesclaires.kybernow.ui.KnTokens.Motion
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/*
 * Le calcul des gestes (docs/mouvement.md), en points. La même règle que `kybernow_rules::motion`, écrite ici pour que
 * les aperçus et les essais, sans bibliothèque native, suivent le même mouvement que l'app ; `FrontTest` la tient aux
 * relevés de la maquette (brand/v3/source/mouvement-vecteurs.json), comme les essais du cœur. Durées et courbes : KnTokens.
 */

@Immutable data class Area(val x: Double, val y: Double, val width: Double, val height: Double)

/** Où en est un front interrompu : le geste contraire repart de là, dans le même sens. */
@Immutable data class Resume(val distance: Double, val fromEnd: Boolean)

/** L'arrivée d'un élément : son retard, puis fondu et glissement. */
@Immutable
data class Entrance(val delay: Double, val duration: Double, val dx: Double, val dy: Double, val curve: Easing) {
    /** De 0, pas encore là, à 1, posé. Le décalage vaut `dx × (1 − part)`. */
    fun at(ms: Double): Double = curve.at((ms - delay) / duration)
}

internal fun Easing.at(x: Double): Double = if (x <= 0) 0.0 else if (x >= 1) 1.0 else transform(x.toFloat()).toDouble()

@Immutable
data class Front(
    val width: Double, val height: Double, val chamfer: Double, val fromEnd: Boolean, val opening: Boolean,
    val start: Double, val end: Double, val duration: Double, val curve: Easing,
) {
    fun distance(ms: Double) = start + (end - start) * curve.at(ms / duration)
    fun resume(ms: Double) = Resume(distance(ms), fromEnd)

    /** L'opacité du trait à l'ouverture, de la surface à la fermeture : entière jusqu'à la moitié du temps. */
    fun fade(ms: Double): Double {
        val p = (ms / duration).coerceIn(0.0, 1.0)
        return if (p <= Motion.frontFadeFrom) 1.0 else (1 - p) / (1 - Motion.frontFadeFrom)
    }

    fun item(a: Area): Entrance {
        val sum = width + height
        val ahead = if (fromEnd) sum - a.x - a.y - a.width - a.height else a.x + a.y
        val s = if (fromEnd) Motion.itemsShift else -Motion.itemsShift
        return Entrance(max(0.0, ahead / sum) * duration * Motion.itemsDelayShare, Motion.itemsDuration, s, s, Motion.itemsCurve)
    }

    companion object {
        private fun origin(w: Double, h: Double, c: Area?): Pair<Boolean, Double> {
            if (c == null) return false to Motion.openStartAlone
            val x = (c.x + c.width / 2).coerceIn(0.0, w)
            val y = (c.y + c.height / 2).coerceIn(0.0, h)
            val end = (x + y) / (w + h) > 0.5
            return end to max(Motion.openStartMin, (if (end) w + h - x - y else x + y) * Motion.openStartShare)
        }

        private fun full(w: Double, h: Double, chamfer: Double, fromEnd: Boolean) = w + h - if (fromEnd) 0.0 else chamfer

        fun open(w: Double, h: Double, chamfer: Double = 0.0, command: Area? = null, resume: Resume? = null): Front {
            val (end, d0) = if (resume != null) resume.fromEnd to resume.distance else origin(w, h, command)
            return Front(w, h, chamfer, end, true, d0, full(w, h, chamfer, end), min(Motion.openMax, Motion.openMin + (w + h) * Motion.openPerPoint), Motion.openCurve)
        }

        fun close(w: Double, h: Double, chamfer: Double = 0.0, command: Area? = null, resume: Resume? = null): Front {
            val (side, near) = origin(w, h, command)
            val end = resume?.fromEnd ?: side
            return Front(w, h, chamfer, end, false, resume?.distance ?: full(w, h, chamfer, end), near * Motion.closeEndShare, Motion.closeDuration, Motion.closeCurve)
        }
    }
}

/** L'élément de rang [index] d'une liste qui arrive ; `null` : au-delà des vingt-quatre premiers, là d'office. */
fun cascadeItem(index: Int, back: Boolean = false, shift: Double = Motion.cascadeShift, delay: Double = 0.0): Entrance? =
    if (index >= Motion.cascadeMaxCount) null
    else Entrance(delay + min(index * Motion.cascadeStep, Motion.cascadeMaxDelay), Motion.cascadeDuration, if (back) -shift else shift, 0.0, Motion.cascadeCurve)

/** Un bloc de la page qui arrive. */
fun swapItem(index: Int, back: Boolean): Entrance? = cascadeItem(index, back, Motion.swapEnterShift, Motion.swapEnterDelay)

/** La page qui part : son opacité et son décalage. */
fun swapLeaving(ms: Double, back: Boolean): Pair<Double, Double> {
    val p = (ms / Motion.swapLeaveDuration).coerceIn(0.0, 1.0)
    return 1 - p to Motion.swapLeaveShift * p * if (back) 1 else -1
}

/** La taille d'une surface change-t-elle assez pour être animée ? */
fun swapGrows(from: Double, to: Double) = abs(to - from) > Motion.swapSizeThreshold
