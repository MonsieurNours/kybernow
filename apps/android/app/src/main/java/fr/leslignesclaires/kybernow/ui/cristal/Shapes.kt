package fr.leslignesclaires.kybernow.ui.cristal

import android.graphics.BlurMaskFilter
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/** Rectangle arrondi dont un coin peut être coupé à 45° : en bas à droite d'office, [top] : en haut à gauche (tiroirs). [square] : ce coin est droit, sans coupe.
 * [part] : le rayon en part de la largeur, à la place de [radius]. */
@Immutable
data class CutShape(val radius: Dp, val chamfer: Dp = 0.dp, val top: Boolean = false, val square: Boolean = false, val part: Float = 0f) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline = with(density) { outline(size, radius.toPx(), chamfer.toPx(), 0f) }

    internal fun outline(size: Size, given: Float, chamfer: Float, inset: Float): Outline {
        val radius = if (part > 0) size.width * part else given
        val r0 = Rect(inset, inset, size.width - inset, size.height - inset)
        val r = max(0f, min(radius - inset, min(r0.width, r0.height) / 2))
        if (square) return Outline.Rounded(RoundRect(r0, CornerRadius(r), CornerRadius(r), CornerRadius.Zero, CornerRadius(r)))
        if (chamfer <= 0f) return Outline.Rounded(RoundRect(r0, CornerRadius(r)))
        // Un trait posé en retrait suit la coupe à la même distance.
        val c = max(0f, chamfer - inset * (2 - sqrt(2f)))
        val p = Path()
        if (top) {
            p.moveTo(r0.left + c, r0.top)
            p.lineTo(r0.right - r, r0.top)
            p.arcTo(Rect(r0.right - 2 * r, r0.top, r0.right, r0.top + 2 * r), -90f, 90f, false)
            p.lineTo(r0.right, r0.bottom - r)
            p.arcTo(Rect(r0.right - 2 * r, r0.bottom - 2 * r, r0.right, r0.bottom), 0f, 90f, false)
            p.lineTo(r0.left + r, r0.bottom)
            p.arcTo(Rect(r0.left, r0.bottom - 2 * r, r0.left + 2 * r, r0.bottom), 90f, 90f, false)
            p.lineTo(r0.left, r0.top + c)
        } else {
            p.moveTo(r0.left + r, r0.top)
            p.lineTo(r0.right - r, r0.top)
            p.arcTo(Rect(r0.right - 2 * r, r0.top, r0.right, r0.top + 2 * r), -90f, 90f, false)
            p.lineTo(r0.right, r0.bottom - c)
            p.lineTo(r0.right - c, r0.bottom)
            p.lineTo(r0.left + r, r0.bottom)
            p.arcTo(Rect(r0.left, r0.bottom - 2 * r, r0.left + 2 * r, r0.bottom), 90f, 90f, false)
            p.lineTo(r0.left, r0.top + r)
            p.arcTo(Rect(r0.left, r0.top, r0.left + 2 * r, r0.top + 2 * r), 180f, 90f, false)
        }
        p.close()
        return Outline.Generic(p)
    }
}

/** Le fond et le bord intérieur d'une surface (`box-shadow: inset 0 0 0 …`), dessinés d'un coup. Coupe nette, sans découpe du contenu. */
fun Modifier.ground(fill: Color, shape: CutShape, line: Color = Color.Unspecified, width: Dp = 1.dp): Modifier = drawWithCache {
    val outer = shape.createOutline(size, layoutDirection, this)
    val w = width.toPx()
    val edge = if (line == Color.Unspecified) null else shape.outline(size, shape.radius.toPx(), shape.chamfer.toPx(), w / 2)
    onDrawBehind {
        if (fill != Color.Unspecified && fill != Color.Transparent) drawOutline(outer, fill)
        if (edge != null) drawOutline(edge, line, style = Stroke(w))
    }
}

/** Une ombre portée, comme `box-shadow: x y flou étalement couleur`. Rien sous la surface elle-même. */
fun Modifier.shade(color: Color, blur: Dp, y: Dp = 0.dp, spread: Dp = 0.dp, shape: CutShape): Modifier = drawWithCache {
    val s = spread.toPx()
    val outline = shape.outline(Size(size.width + 2 * s, size.height + 2 * s), shape.radius.toPx() + s, shape.chamfer.toPx(), 0f)
    val path = Path().apply { addOutline2(outline) }
    val hole = Path().apply { addOutline2(shape.createOutline(size, layoutDirection, this@drawWithCache)) }
    val paint = Paint().apply { this.color = color }
    val sigma = blur.toPx() / 2
    if (sigma > 0.5f) paint.asFrameworkPaint().maskFilter = BlurMaskFilter((sigma - 0.5f) / 0.57735f, BlurMaskFilter.Blur.NORMAL)
    onDrawBehind {
        drawIntoCanvas { c ->
            c.save()
            c.clipPath(hole, androidx.compose.ui.graphics.ClipOp.Difference)
            c.translate(-s, y.toPx() - s)
            c.drawPath(path, paint)
            c.restore()
        }
    }
}

private fun Path.addOutline2(o: Outline) = when (o) {
    is Outline.Rectangle -> addRect(o.rect)
    is Outline.Rounded -> addRoundRect(o.roundRect)
    is Outline.Generic -> addPath(o.path)
}

/** Le contour du focus : deux points de la teinte, à trois points du bord ; à la télé, [KnTokens.Size] agrandi. */
fun Modifier.focusRing(on: Boolean, color: Color, radius: Dp = KnTokens.Radius.control, gap: Dp = KnTokens.Size.focusGap, width: Dp = KnTokens.Size.focusWidth): Modifier =
    if (!on) this else drawBehind {
        val w = width.toPx()
        val e = gap.toPx() + w / 2
        val r = if (radius.toPx() <= 0f) 0f else radius.toPx() + e
        drawRoundRect(color, Offset(-e, -e), Size(size.width + 2 * e, size.height + 2 * e), CornerRadius(r), Stroke(w))
    }

// Pictos

/** Les tracés lus une fois. */
private val paths = HashMap<String, Path>()
fun knPath(d: String): Path = paths.getOrPut(d) { PathParser().parsePathString(d).toPath() }

/** Un picto de la grille de 24, à la taille du texte qu'il accompagne ([sideFor]). [icon] : un tracé de [KnTokens.Icons]. */
@Composable
fun Picto(icon: String, side: Dp, modifier: Modifier = Modifier, color: Color = Color.Unspecified, filled: Boolean = false, stroke: Float = KnTokens.Size.iconStroke) {
    val ink = color.takeOrElse { LocalCristal.current.text }
    Spacer(modifier.size(side).drawBehind { picto(icon, ink, filled, stroke) })
}

fun DrawScope.picto(icon: String, color: Color, filled: Boolean = false, stroke: Float = KnTokens.Size.iconStroke) {
    val path = knPath(icon)
    scale(size.width / 24f, size.height / 24f, Offset.Zero) {
        if (filled) drawPath(path, color, style = Fill) else drawPath(path, color, style = Stroke(stroke, miter = 4f, cap = StrokeCap.Butt, join = StrokeJoin.Miter))
    }
}

/** Le côté d'un picto posé dans un texte de cette taille. */
fun sideFor(text: Float): Dp = (text * KnTokens.Size.iconScale).dp

// Voyant

/** L'état d'un ordinateur : plein, en ligne ; à moitié, en attente ; vide, éteint. Toujours à côté d'un mot. */
enum class Dot { On, Waiting, Off, Warning }

@Composable
fun StateDot(state: Dot, text: Float = 16f, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val color = when (state) { Dot.On -> p.ok; Dot.Waiting -> p.accent; Dot.Off -> p.faint; Dot.Warning -> p.warn }
    Spacer(modifier.size((text * KnTokens.Size.dotScale).dp).drawBehind {
        val r = CornerRadius(KnTokens.Radius.dot.toPx())
        val w = 1.dp.toPx()
        if (state == Dot.On || state == Dot.Warning) return@drawBehind drawRoundRect(color, cornerRadius = r)
        if (state == Dot.Waiting) {
            val half = Path().apply { moveTo(0f, 0f); lineTo(size.width, 0f); lineTo(0f, size.height); close() }
            val whole = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, size), r)) }
            drawPath(Path().apply { op(half, whole, androidx.compose.ui.graphics.PathOperation.Intersect) }, color)
        }
        drawRoundRect(color, Offset(w / 2, w / 2), Size(size.width - w, size.height - w), CornerRadius(max(0f, r.x - w / 2)), Stroke(w))
    })
}
