package fr.leslignesclaires.kybernow.ui.gamepads

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.core.content.res.ResourcesCompat
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Pad
import fr.leslignesclaires.kybernow.model.PadAxes
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal

/** Le signe d'une manette : ceux d'une DualSense, d'une Xbox ou d'une Switch. */
enum class PadSigns { PLAYSTATION, XBOX, NINTENDO }

private const val BODY = "M250 128C330 112 405 116 500 116S670 112 750 128C846 142 884 196 908 292C938 412 954 522 906 572C868 608 818 590 780 530C748 480 718 464 658 464H342C282 464 252 480 220 530C182 590 132 608 94 572C46 522 62 412 92 292C116 196 154 142 250 128Z"
private const val L2 = "M176 100C184 44 214 26 256 26C300 26 322 50 326 98Z"
private const val R2 = "M824 100C816 44 786 26 744 26C700 26 678 50 674 98Z"
private const val L1 = "M156 142C190 108 270 98 346 104L342 124C272 118 204 124 164 156Z"
private const val R1 = "M844 142C810 108 730 98 654 104L658 124C728 118 796 124 836 156Z"
private const val TOUCH = "M398 142H602L590 268Q588 282 574 282H426Q412 282 410 268Z"
private const val ARROW = "M-20-66Q-20-74-12-74H12Q20-74 20-66V-34L0-14L-20-34Z"

/** Les gâchettes, à côté des boutons de [Pad]. */
internal const val PAD_L2 = 100 + Pad.L2
internal const val PAD_R2 = 100 + Pad.R2

/** Les boutons tenus, croix directionnelle et gâchettes comprises, quelle que soit la façon dont la manette les annonce. */
internal fun PadLive.held(): Set<Int> = buildSet {
    addAll(buttons)
    if (axes.hatY < 0) add(Pad.UP)
    if (axes.hatY > 0) add(Pad.DOWN)
    if (axes.hatX < 0) add(Pad.LEFT)
    if (axes.hatX > 0) add(Pad.RIGHT)
    if (axes.l2 > 650) add(PAD_L2)
    if (axes.r2 > 650) add(PAD_R2)
}

private fun shape(d: String) = PathParser().parsePathString(d).toPath()

/**
 * La manette dessinée (docs/refonte-0.90, `jeux.js`) : elle s'allume sous les doigts. [live] n'est lu qu'au dessin : un stick
 * qui bouge ne recompose rien. [tried] : les touches déjà essayées, cerclées de vert ; [warn] : le stick qui
 * bouge tout seul, cerclé d'orange.
 */
@Composable
fun PadDrawing(signs: PadSigns, live: () -> PadLive?, modifier: Modifier = Modifier, warn: Int = -1, tried: () -> Set<Int> = { emptySet() }) {
    val p = LocalCristal.current
    val context = LocalContext.current
    val shapes = remember { listOf(BODY, L2, R2, L1, R1, TOUCH, ARROW).map(::shape) }
    val name = when (signs) { PadSigns.PLAYSTATION -> "DualSense"; PadSigns.XBOX -> "Xbox"; PadSigns.NINTENDO -> "Nintendo" }
    val pen = remember { android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { textAlign = android.graphics.Paint.Align.CENTER; typeface = ResourcesCompat.getFont(context, R.font.archivo); fontVariationSettings = "'wght' 640" } }
    Spacer(modifier.aspectRatio(1000f / 620f).semantics { contentDescription = name }.drawWithCache {
        val k = size.width / 1000f
        val (body, l2, r2, l1, r1, touch, arrow) = Shapes(shapes)
        onDrawBehind {
            val state = live()
            val on = state?.held() ?: emptySet()
            val seen = tried()
            val axes = state?.axes ?: PadAxes.REST
            val sony = signs == PadSigns.PLAYSTATION
            fun edge(b: Int) = if (b in seen) p.ok else p.muted
            fun wide(b: Int, w: Float) = Stroke(if (b in seen) 4f else w, join = StrokeJoin.Round)
            fun DrawScope.word(text: String, x: Float, y: Float, s: Float, c: Color) { pen.textSize = s; pen.color = android.graphics.Color.argb(c.alpha, c.red, c.green, c.blue); drawContext.canvas.nativeCanvas.drawText(text, x, y, pen) }
            fun DrawScope.key(path: Path, b: Int, fill: Color = p.relief, w: Float = 2.5f) { drawPath(path, if (b in on) p.fill else fill); drawPath(path, if (b in on) p.fill else edge(b), style = wide(b, w)) }
            fun DrawScope.round(b: Int, x: Float, y: Float, r: Float) { drawCircle(if (b in on) p.fill else p.relief, r, Offset(x, y)); drawCircle(if (b in on) p.fill else edge(b), r, Offset(x, y), style = wide(b, 2f)) }
            scale(k, k, Offset.Zero) {
                // Les gâchettes se remplissent avec la pression.
                for ((path, b, v) in listOf(Triple(l2, PAD_L2, axes.l2), Triple(r2, PAD_R2, axes.r2))) {
                    val level = maxOf(v / 32767f, if (b in on && v == 0) 1f else 0f)
                    drawPath(path, p.surface)
                    if (level > 0.02f) clipPath(path) { drawRect(p.fill, Offset(0f, 102f - 82f * level), androidx.compose.ui.geometry.Size(1000f, 200f)) }
                    drawPath(path, edge(b), style = wide(b, 2.5f))
                    val left = b == PAD_L2
                    word(if (signs == PadSigns.XBOX) (if (left) "LT" else "RT") else if (signs == PadSigns.NINTENDO) (if (left) "ZL" else "ZR") else if (left) "L2" else "R2", if (left) 250f else 750f, 68f, 23f, if (level > 0.5f) p.onFill else p.textSecond)
                }
                key(l1, Pad.L1); key(r1, Pad.R1)
                drawPath(body, p.surface); drawPath(body, p.muted, style = Stroke(2.5f, join = StrokeJoin.Round))
                fun pill(x: Float, y: Float, w: Float, h: Float, r: Float) = Path().apply { addRoundRect(RoundRect(Rect(Offset(x, y), androidx.compose.ui.geometry.Size(w, h)), CornerRadius(r))) }
                if (sony) { drawPath(touch, p.relief); drawPath(touch, p.muted, style = Stroke(2f, join = StrokeJoin.Round)) }
                else { val share = pill(474f, 292f, 52f, 24f, 12f); drawPath(share, p.relief); drawPath(share, p.muted, style = Stroke(2f)) }
                key(if (sony) pill(348f, 150f, 20f, 46f, 10f) else pill(424f, 232f, 34f, 34f, 17f), Pad.BACK, w = 2f)
                key(if (sony) pill(632f, 150f, 20f, 46f, 10f) else pill(542f, 232f, 34f, 34f, 17f), Pad.START, w = 2f)
                round(Pad.GUIDE, 500f, if (sony) 384f else 184f, if (sony) 21f else 28f)
                val cross = if (sony) Offset(235f, 240f) else Offset(372f, 384f)
                for ((b, turn) in listOf(Pad.UP to 0f, Pad.RIGHT to 90f, Pad.DOWN to 180f, Pad.LEFT to 270f)) translate(cross.x, cross.y) { drawContext.transform.rotate(turn, Offset.Zero); key(arrow, b, w = 2f); drawContext.transform.rotate(-turn, Offset.Zero) }
                val letters = if (signs == PadSigns.NINTENDO) listOf("B", "A", "Y", "X") else listOf("A", "B", "X", "Y")
                listOf(Triple(Pad.A, 765f, 306f), Triple(Pad.B, 831f, 240f), Triple(Pad.X, 699f, 240f), Triple(Pad.Y, 765f, 174f)).forEachIndexed { i, (b, x, y) ->
                    round(b, x, y, 32f)
                    val ink = if (b in on) p.onFill else p.textSecond
                    val line = Stroke(3.4f, join = StrokeJoin.Round)
                    if (!sony) word(letters[i], x, y + 10f, 26f, ink) else when (i) {
                        0 -> { drawLine(ink, Offset(x - 13, y - 13), Offset(x + 13, y + 13), 3.4f); drawLine(ink, Offset(x + 13, y - 13), Offset(x - 13, y + 13), 3.4f) }
                        1 -> drawCircle(ink, 15f, Offset(x, y), style = line)
                        2 -> drawRect(ink, Offset(x - 13, y - 13), androidx.compose.ui.geometry.Size(26f, 26f), style = line)
                        else -> drawPath(Path().apply { moveTo(x, y - 16); lineTo(x + 16, y + 11); lineTo(x - 16, y + 11); close() }, ink, style = line)
                    }
                }
                val left = if (sony) Offset(372f, 384f) else Offset(235f, 240f)
                for ((b, at, m) in listOf(Triple(Pad.LEFT_STICK, left, Offset(axes.lx / 32767f, axes.ly / 32767f)), Triple(Pad.RIGHT_STICK, Offset(628f, 384f), Offset(axes.rx / 32767f, axes.ry / 32767f)))) {
                    drawCircle(p.band, 62f, at); drawCircle(if (b == warn) p.warn else edge(b), 62f, at, style = wide(b, 2f))
                    val c = at + m * 30f
                    val moves = m.getDistance() > 0.08f
                    drawCircle(if (b in on) p.fill else p.relief, 42f, c)
                    drawCircle(if (b in on) p.fill else if (b == warn) p.warn else if (moves) p.accent else p.muted, 42f, c, style = Stroke(if (moves) 4f else 2.5f))
                    drawCircle(p.muted, 27f, c, style = Stroke(1.5f))
                }
            }
        }
    })
}

private class Shapes(private val all: List<Path>) {
    operator fun component1() = all[0]
    operator fun component2() = all[1]
    operator fun component3() = all[2]
    operator fun component4() = all[3]
    operator fun component5() = all[4]
    operator fun component6() = all[5]
    operator fun component7() = all[6]
}
