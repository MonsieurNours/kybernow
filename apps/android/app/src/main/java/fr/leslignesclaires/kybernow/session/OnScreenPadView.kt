package fr.leslignesclaires.kybernow.session

import android.content.Context
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemGestures
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.changedToDownIgnoreConsumed
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import fr.leslignesclaires.kybernow.core.Pad
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.cristal.wordPaint
import kotlin.math.roundToInt

/**
 * La manette à l'écran, par-dessus l'image : tout l'écran prend les doigts (le reste de l'écran
 * ne sert plus de souris), chaque doigt va à la commande qu'il touche ([OnScreenPad]). Placée
 * sous les autres éléments de la session (barre, rangée du clavier, feuilles), qui gardent leurs
 * touchers. Hors des zones sûres : encoche et gestes du système (Retour sur les côtés, accueil en
 * bas, volet en haut), pour qu'un pouce ne déclenche pas un geste d'Android.
 *
 * Charte 0.90 (docs/refonte-0.90/SESSION.md) : des touches d'encre à demi transparentes, un filet clair ; celle que le
 * doigt tient devient claire et s'enfonce.
 */
@Composable
fun OnScreenPadLayer(ui: SessionUi) {
    val pad = ui.pad
    val density = LocalDensity.current
    val context = LocalContext.current
    val insets = WindowInsets.displayCutout.union(WindowInsets.systemGestures)
    val l = insets.getLeft(density, LayoutDirection.Ltr).toFloat()
    val t = insets.getTop(density).toFloat()
    val r = insets.getRight(density, LayoutDirection.Ltr).toFloat()
    val b = insets.getBottom(density).toFloat()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        val simple = pad.simple
        val word = texts().session(if (simple) "onScreenPad.full" else "onScreenPad.simple")
        val geo = remember(w, h, l, t, r, b, ui.padSize, simple, word, density.density) {
            // Le dessin a sa taille propre : la taille du texte d'Android ne la change pas.
            val d = density.density
            PadGeometry.compute(w, h, l, t, r, b, d, ui.padSize, simple, wordPaint(context, 14 * d, 560).measureText(word) / d + 26)
        }
        SideEffect { pad.geometry = geo }
        val ink = remember(geo.u, word, ui.console != null) { PadInk(context, geo.u, word, ui.console != null) }
        val opacity = ui.padOpacity / 70f
        Canvas(Modifier.fillMaxSize().pointerInput(pad) { padTouches(pad) }) { drawPad(pad, geo, opacity, ink) }
        // Le bouton de disposition, pour les lecteurs d'écran (le toucher passe par le dessin).
        val sw = geo[PadControl.SWITCH]
        val label = texts().session(if (simple) "onScreenPad.fullController" else "onScreenPad.simpleController")
        Box(
            Modifier.offset { IntOffset((sw.left - sw.reach).roundToInt(), (sw.top - sw.reach).roundToInt()) }
                .size(with(density) { ((sw.hw + sw.reach) * 2).toDp() }, with(density) { ((sw.hh + sw.reach) * 2).toDp() })
                .semantics {
                    contentDescription = label
                    role = Role.Button
                    onClick(label) { pad.onSwitch(); true }
                },
        )
    }
}

/** Les doigts (pas la souris, qui reste une souris) vers la manette ; tout relâché si la couche s'en va. */
private suspend fun PointerInputScope.padTouches(pad: OnScreenPad) {
    try {
        awaitPointerEventScope {
            while (true) {
                val e = awaitPointerEvent()
                for (c in e.changes) {
                    if (c.type == PointerType.Mouse) continue
                    val id = c.id.value
                    when {
                        c.changedToDownIgnoreConsumed() -> pad.down(id, c.position.x, c.position.y, c.uptimeMillis)
                        c.changedToUpIgnoreConsumed() -> pad.up(id, c.uptimeMillis)
                        c.pressed && c.positionChanged() -> pad.move(id, c.position.x, c.position.y)
                    }
                    c.consume()
                }
            }
        }
    } finally {
        pad.releaseAll()
    }
}

// MARK: - Dessin

/** Tout ce que le dessin garde d'une image à l'autre : lettres, chemins, pinceaux (rien ne se crée pendant qu'on joue). */
private class PadInk(context: Context, val u: Float, val word: String, playstation: Boolean) {
    val big = wordPaint(context, 16 * u, 640).apply { textAlign = android.graphics.Paint.Align.CENTER }
    val small = wordPaint(context, 14 * u, 560).apply { textAlign = android.graphics.Paint.Align.CENTER }
    // Une console PlayStation : les symboles de sa manette, aux mêmes places (Croix en bas, Rond à droite).
    val face = if (playstation) arrayOf("△", "□", "○", "✕") else arrayOf("Y", "X", "B", "A")
    val shoulders = if (playstation) arrayOf("L2", "L1", "R1", "R2") else arrayOf("LT", "LB", "RB", "RT")
    val ring = Stroke(1.5f * u)
    val glyph = Stroke(1.6f * u, cap = StrokeCap.Round, join = StrokeJoin.Round)
    val arrow = Path().apply { moveTo(-5.5f * u, 0f); lineTo(5.5f * u, 0f); moveTo(1.5f * u, -4 * u); lineTo(5.5f * u, 0f); lineTo(1.5f * u, 4 * u) }
}

private val Dark = Color(0xFF090D12)
private val Plaster = Color(0xFFE3EDF0)
private val Written = Color(0xFF05070A)
private val DPAD = intArrayOf(Pad.UP, Pad.LEFT, Pad.RIGHT, Pad.DOWN)
private val TURN = floatArrayOf(-90f, 180f, 0f, 90f)
private val FACE = intArrayOf(Pad.Y, Pad.X, Pad.B, Pad.A)

private fun DrawScope.drawPad(pad: OnScreenPad, g: PadGeometry, opacity: Float, k: PadInk) {
    val pressed = pad.pressed
    for (s in g.shapes(pad.simple)) {
        when (s.control) {
            PadControl.LEFT_STICK -> stick(s, pad.left, g, opacity, k)
            PadControl.RIGHT_STICK -> stick(s, pad.right, g, opacity, k)
            PadControl.DPAD -> for (i in DPAD.indices) {
                val o = 41 * g.u
                val x = s.cx + if (i == 1) -o else if (i == 2) o else 0f
                val y = s.cy + if (i == 0) -o else if (i == 3) o else 0f
                key(x, y, 22 * g.u, 22 * g.u, 8 * g.u, DPAD[i] in pressed, opacity, k) { c -> translate(x, y) { rotate(TURN[i], Offset.Zero) { drawPath(k.arrow, c, style = k.glyph) } } }
            }
            PadControl.FACE -> for (i in FACE.indices) {
                val (cx, cy) = g.faceCenter(FACE[i])
                key(cx, cy, g.faceRadius, g.faceRadius, g.faceRadius, FACE[i] in pressed, opacity, k) { word(k.face[i], cx, cy, k.big, it, k.u) }
            }
            PadControl.LB -> shoulder(s, if (Pad.L1 in pressed) 1f else 0f, k.shoulders[1], opacity, k)
            PadControl.RB -> shoulder(s, if (Pad.R1 in pressed) 1f else 0f, k.shoulders[2], opacity, k)
            PadControl.LT -> shoulder(s, pad.lt, k.shoulders[0], opacity, k)
            PadControl.RT -> shoulder(s, pad.rt, k.shoulders[3], opacity, k)
            PadControl.VIEW -> key(s.cx, s.cy, s.hw, s.hh, s.hh, Pad.BACK in pressed, opacity, k) { c ->
                val d = 8 * k.u
                drawRoundRect(c, Offset(s.cx - d * 0.8f, s.cy - d * 0.8f), Size(d, d), CornerRadius(1.5f * k.u), style = k.glyph)
                drawRoundRect(c, Offset(s.cx - d * 0.2f, s.cy - d * 0.2f), Size(d, d), CornerRadius(1.5f * k.u), style = k.glyph)
            }
            PadControl.GUIDE -> key(s.cx, s.cy, s.hw, s.hh, s.hh, Pad.GUIDE in pressed, opacity, k) { c ->
                drawCircle(c, 7.5f * k.u, Offset(s.cx, s.cy), style = k.glyph)
                drawCircle(c, 4 * k.u, Offset(s.cx, s.cy))
            }
            PadControl.MENU -> key(s.cx, s.cy, s.hw, s.hh, s.hh, Pad.START in pressed, opacity, k) { c ->
                for (i in -1..1) drawLine(c, Offset(s.cx - 6 * k.u, s.cy + i * 4.5f * k.u), Offset(s.cx + 6 * k.u, s.cy + i * 4.5f * k.u), 1.6f * k.u, StrokeCap.Round)
            }
            PadControl.SWITCH -> key(s.cx, s.cy, s.hw, s.hh, 8 * k.u, pad.switchDown, opacity, k) { word(k.word, s.cx, s.cy, k.small, it, k.u) }
        }
    }
}

private fun fill(alpha: Float, opacity: Float) = Dark.copy(alpha = (alpha * opacity).coerceIn(0f, 0.9f))
private fun line(alpha: Float, opacity: Float) = Color.White.copy(alpha = alpha * (0.6f + 0.4f * opacity).coerceAtMost(1.3f))

/** Une touche : encre à demi transparente et filet clair ; sous le doigt, claire, un peu enfoncée. */
private inline fun DrawScope.key(cx: Float, cy: Float, hw: Float, hh: Float, radius: Float, on: Boolean, opacity: Float, k: PadInk, sign: DrawScope.(Color) -> Unit) {
    val at = Offset(cx - hw, cy - hh)
    val size = Size(hw * 2, hh * 2)
    if (on) scale(0.93f, Offset(cx, cy)) { drawRoundRect(Plaster, at, size, CornerRadius(radius)); sign(Written) }
    else {
        drawRoundRect(fill(0.5f, opacity), at, size, CornerRadius(radius))
        ring(at, size, radius, line(0.55f, opacity), k)
        sign(Color.White)
    }
}

private fun DrawScope.ring(at: Offset, size: Size, radius: Float, c: Color, k: PadInk) {
    val w = k.ring.width
    drawRoundRect(c, Offset(at.x + w / 2, at.y + w / 2), Size(size.width - w, size.height - w), CornerRadius(radius - w / 2), style = k.ring)
}

/** Une gâchette se remplit à mesure qu'on la tire ; à fond, elle est claire comme les autres touches. */
private fun DrawScope.shoulder(s: PadShape, value: Float, text: String, opacity: Float, k: PadInk) {
    val full = value >= 0.99f
    key(s.cx, s.cy, s.hw, s.hh, 9 * k.u, full, opacity, k) { c ->
        if (!full && value > 0f) clipRect(s.left, s.top, s.right, s.top + s.hh * 2 * value) { drawRoundRect(Plaster.copy(alpha = 0.55f), Offset(s.left, s.top), Size(s.hw * 2, s.hh * 2), CornerRadius(9 * k.u)) }
        word(text, s.cx, s.cy, k.big, c, k.u)
    }
}

private fun DrawScope.stick(s: PadShape, st: StickState, g: PadGeometry, opacity: Float, k: PadInk) {
    val at = Offset(s.left, s.top)
    val size = Size(s.hw * 2, s.hh * 2)
    drawRoundRect(fill(0.34f, opacity), at, size, CornerRadius(s.hw))
    ring(at, size, s.hw, line(if (st.touched) 0.8f else 0.45f, opacity), k)
    drawCircle(Plaster.copy(alpha = if (st.clicked) 1f else (0.72f * (0.6f + 0.4f * opacity)).coerceAtMost(0.9f)), g.knobRadius * if (st.clicked) 0.9f else 1f, Offset(s.cx + st.x * g.knobTravel, s.cy + st.y * g.knobTravel))
}

/** Un mot centré ; blanc, une ombre d'encre le garde lisible sur une image claire. */
private fun DrawScope.word(text: String, cx: Float, cy: Float, p: android.text.TextPaint, c: Color, u: Float) = drawIntoCanvas {
    p.color = c.toArgb()
    if (c == Color.White) p.setShadowLayer(2.6f * u, 0f, 0f, 0xFF000000.toInt()) else p.clearShadowLayer()
    it.nativeCanvas.drawText(text, cx, cy - (p.fontMetrics.ascent + p.fontMetrics.descent) / 2, p)
}
