package fr.leslignesclaires.kybernow.ui.cristal

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import kotlin.math.roundToInt

/**
 * Une image qui remplit sa place, rognée au centre. Bien plus grande que sa place, elle est réduite une fois, par moitiés,
 * à la taille exacte : pas de scintillement sur une télé (un pixel par point), et rien à refaire à chaque dessin.
 */
@Composable
fun Picture(image: ImageBitmap, modifier: Modifier = Modifier, filter: ColorFilter? = null) = Spacer(
    modifier.fillMaxSize().drawWithCache {
        val fitted = runCatching { image.asAndroidBitmap().fitted(size.width.roundToInt(), size.height.roundToInt()) }.getOrNull()?.asImageBitmap()
        onDrawBehind { if (fitted != null) drawImage(fitted, colorFilter = filter) }
    },
)

private fun Bitmap.fitted(w: Int, h: Int): Bitmap? {
    if (w <= 0 || h <= 0 || width <= 0 || height <= 0) return null
    val k = maxOf(w / width.toFloat(), h / height.toFloat())
    val cw = (w / k).roundToInt().coerceIn(1, width)
    val ch = (h / k).roundToInt().coerceIn(1, height)
    val x = (width - cw) / 2
    val y = (height - ch) / 2
    var from = Rect(x, y, x + cw, y + ch)
    var source = this
    val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    fun step(sw: Int, sh: Int) {
        val out = Bitmap.createBitmap(sw, sh, Bitmap.Config.ARGB_8888)
        Canvas(out).drawBitmap(source, from, Rect(0, 0, sw, sh), paint)
        if (source !== this) source.recycle()
        source = out
        from = Rect(0, 0, sw, sh)
    }
    while (from.width() >= w * 2 && from.height() >= h * 2) step(from.width() / 2, from.height() / 2)
    if (from.width() != w || from.height() != h || source === this) step(w, h)
    return source
}
