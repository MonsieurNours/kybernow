package fr.leslignesclaires.kybernow.ui.cristal

import android.graphics.Shader
import android.graphics.BitmapShader
import android.graphics.Bitmap
import android.content.Context
import android.graphics.Typeface
import android.icu.text.BreakIterator
import android.text.TextPaint
import androidx.compose.foundation.layout.Spacer
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.takeOrElse
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.AlignmentLine
import androidx.compose.ui.layout.FirstBaseline
import androidx.compose.ui.layout.LastBaseline
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.MeasurePolicy
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.res.ResourcesCompat
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.ui.KnTokens
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Un style de texte et sa mesure. [size] en points de la maquette ; [leading] et [tracking] en part de la taille. */
@Immutable
data class KnStyle(val mono: Boolean, val weight: Int, val width: Float, val size: Float, val leading: Float, val tracking: Float = 0f, val slant: Float = 0f) {
    companion object {
        fun of(s: KnTokens.Style, size: Float? = null, leading: Float? = null, tracking: Float? = null) =
            KnStyle(s.mono, s.weight, s.width, size ?: s.size ?: 16f, leading ?: s.leading ?: 1.45f, tracking ?: s.tracking)

        fun body(size: Float = 16f, weight: Int = 400, leading: Float = 1.45f) = KnStyle(false, weight, 100f, size, leading)
        fun title(size: Float, leading: Float = 1.06f, tracking: Float = -0.018f) = KnStyle(false, 640, 125f, size, leading, tracking)
        fun mono(size: Float, weight: Int = 400, leading: Float = 1.45f, tracking: Float = -0.02f) = KnStyle(true, weight, 100f, size, leading, tracking)
    }
}

/** Comment un texte passe à la ligne, comme `text-wrap` dans les maquettes. */
enum class Wrap { Plain, Balance, Pretty }

/** Les pinceaux déjà faits : instancier une police variable coûte, et un même style sert partout. Fil de l'interface seulement. */
private object Paints {
    private data class Key(val mono: Boolean, val weight: Int, val width: Float, val px: Float, val tracking: Float, val slant: Float)
    private val made = HashMap<Key, TextPaint>()
    private val faces = HashMap<Triple<Boolean, Int, Float>, Typeface>()
    private var archivo: Typeface? = null
    private var martian: Typeface? = null

    private val inks = HashMap<Int, Shader>()

    /**
     * La couleur donnée par une texture d'un pixel. Android épaissit les lettres claires et affine les foncées d'après la couleur
     * du pinceau (10 % d'encre d'écart sur nos boutons) ; d'une texture, il ne sait pas la clarté, et les laisse telles que dessinées.
     */
    fun even(color: Int): Shader = inks[color or OPAQUE] ?: run {
        if (inks.size > 64) inks.clear()
        BitmapShader(Bitmap.createBitmap(intArrayOf(color or OPAQUE), 1, 1, Bitmap.Config.ARGB_8888), Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).also { inks[color or OPAQUE] = it }
    }
    private const val OPAQUE = 0xFF shl 24

    fun of(context: Context, s: KnStyle, px: Float, weight: Int): TextPaint = made.getOrPut(Key(s.mono, weight, s.width, px, s.tracking, s.slant)) {
        TextPaint(TextPaint.ANTI_ALIAS_FLAG or TextPaint.SUBPIXEL_TEXT_FLAG or TextPaint.LINEAR_TEXT_FLAG).apply {
            hinting = TextPaint.HINTING_OFF
            textSize = px
            letterSpacing = s.tracking
            fontFeatureSettings = "'lnum','tnum'"
            if (s.slant != 0f) textSkewX = -kotlin.math.tan(Math.toRadians(s.slant.toDouble())).toFloat()
            // La variante est tirée une fois de la police, puis partagée par toutes les tailles.
            val known = faces[Triple(s.mono, weight, s.width)]
            if (known != null) typeface = known else {
                typeface = if (s.mono) martian ?: ResourcesCompat.getFont(context, R.font.martian_mono).also { martian = it }
                else archivo ?: ResourcesCompat.getFont(context, R.font.archivo).also { archivo = it }
                // Sans « wdth », Martian Mono s'ouvre à sa plus grande largeur (112,5), pas à celle des maquettes.
                fontVariationSettings = if (s.mono) "'wght' $weight, 'wdth' 100" else "'wght' $weight, 'wdth' ${s.width}"
                faces[Triple(s.mono, weight, s.width)] = typeface
            }
        }
    }
}

/** Un morceau de même graisse d'une ligne. */
private class Run(val from: Int, val to: Int, val paint: TextPaint, val x: Float)
private class Line(val runs: List<Run>, val width: Float, val text: String)

/**
 * Un texte mis en lignes au point près comme les maquettes : interligne fractionnaire, ligne de base arrondie comme
 * Chrome, titres équilibrés, pas de mot seul en fin de paragraphe. Le texte de Compose arrondit chaque ligne au pixel
 * et coupe autrement ; celui-ci se dessine aussi sans reconstruire de paragraphe.
 */
private class Laid(val said: String, private val bold: BooleanArray?, val style: KnStyle, private val density: Density, private val context: Context, private val boldWeight: Int) {
    /** Nos polices n'ont pas l'espace fine insécable : dessinée par une autre, elle emporterait la ponctuation. L'espace fine la remplace, les coupures restent celles du texte. */
    val text = said.replace('\u202F', THIN)
    private val size = with(density) { style.size.sp.toPx() }
    private val dp = density.density
    /** Interligne, en pixels. */
    val line = size * style.leading
    private val plain = Paints.of(context, style, size, style.weight)
    private val strong get() = Paints.of(context, style, size, boldWeight)
    /** De la tête de la ligne à sa ligne de base : montée et descente arrondies au point, demi-interligne vers le bas. */
    val baseline: Float

    init {
        val m = plain.fontMetrics
        val up = (-m.ascent / dp).roundToInt() * dp
        val down = (m.descent / dp).roundToInt() * dp
        baseline = floor((line - up - down) / 2 / dp + 0.001f) * dp + up
    }

    private fun measure(from: Int, to: Int, out: MutableList<Run>? = null): Float {
        var x = 0f
        var i = from
        while (i < to) {
            var j = i + 1
            // L'espace fine insécable garde la largeur qu'elle a dans les maquettes : aucune de nos polices ne l'a.
            if (text[i] == THIN) { x += size * THIN_WIDTH; i++; continue }
            while (j < to && text[j] != THIN && bold?.get(j) == bold?.get(i)) j++
            val p = if (bold?.get(i) == true) strong else plain
            out?.add(Run(i, j, p, x))
            x += p.getRunAdvance(text, i, j, i, j, false, j)
            i = j
        }
        return x
    }

    /** Une ligne, sans les espaces où elle se coupe. */
    private fun lineOf(from: Int, to: Int): Line {
        var e = to
        while (e > from && (text[e - 1] == ' ' || text[e - 1] == '\n')) e--
        val runs = ArrayList<Run>(1)
        return Line(runs, measure(from, e, runs), text)
    }

    private fun trimmed(from: Int, to: Int): Float {
        var e = to
        while (e > from && (text[e - 1] == ' ' || text[e - 1] == '\n')) e--
        return measure(from, e)
    }

    private val stops: IntArray by lazy {
        val it = BreakIterator.getLineInstance()
        it.setText(said)
        val l = ArrayList<Int>()
        var p = it.next()
        // « 24 Mbit/s », « 60 i/s » : jamais coupés à la barre ; une adresse, elle, peut l'être.
        fun unit(p: Int) = p > 0 && p < said.length && said[p - 1] == '/' && said[p] == 's' && said.getOrNull(p + 1)?.isLetter() != true
        while (p != BreakIterator.DONE) { if (!unit(p)) l += p; p = it.next() }
        l.toIntArray()
    }

    /** Les fins de ligne pour une largeur, à partir de [start]. */
    private fun breaks(width: Float, start: Int = 0): List<Int> {
        val out = ArrayList<Int>()
        var from = start
        var last = -1
        for (s in stops) {
            if (s <= start) continue
            if (last > from && trimmed(from, s) > width + 0.01f) { out += last; from = last }
            // Un mot plus large que la place : coupé où il faut, jamais sorti de l'écran.
            while (trimmed(from, s) > width + 0.01f && s - from > 1) {
                var n = from + 1
                while (n < s && measure(from, n + 1) <= width) n++
                if (n >= s) break
                out += n
                from = n
            }
            last = s
            if (text[s - 1] == '\n') { out += s; from = s }
        }
        if (from < text.length || out.isEmpty()) out += text.length
        return out
    }

    private fun tightest(count: Int, width: Float, start: Int = 0): Float {
        var lo = 0f
        var hi = width
        while (hi - lo > 1f) {
            val mid = (lo + hi) / 2
            if (breaks(mid, start).size > count) lo = mid else hi = mid
        }
        return hi
    }

    fun lines(width: Float, wrap: Wrap, max: Int): List<Line> {
        if (text.isEmpty()) return listOf(Line(emptyList(), 0f, text))
        var ends = breaks(width)
        val broken = text.contains('\n')
        if (ends.size > 1 && !broken) when (wrap) {
            Wrap.Balance -> if (ends.size <= 6) breaks(tightest(ends.size, width)).let { if (it.size == ends.size) ends = it }
            Wrap.Pretty -> ends = pretty(ends, width)
            Wrap.Plain -> {}
        }
        if (ends.size > max) {
            val kept = ends.take(max - 1)
            val from = kept.lastOrNull() ?: 0
            var from0 = 0
            return kept.map { e -> lineOf(from0, e).also { from0 = e } } + cut(from, width)
        }
        var from = 0
        return ends.map { e -> lineOf(from, e).also { from = e } }
    }

    /** Ce texte serait-il abrégé ? */
    fun shortened(width: Float, wrap: Wrap, max: Int) = lines(width, wrap, max).last().let { it.text !== text }

    /** « … » au bout d'une ligne trop longue. */
    private fun cut(from: Int, width: Float): Line {
        val whole = lineOf(from, text.length)
        if (whole.width <= width) return whole
        val dots = plain.getRunAdvance("…", 0, 1, 0, 1, false, 1)
        var n = text.length
        while (n > from && measure(from, n) + dots > width) n--
        while (n > from && text[n - 1] == ' ') n--
        val short = text.substring(from, n) + "…"
        return Line(listOf(Run(0, short.length, if (bold?.getOrNull(from) == true) strong else plain, 0f)), measure(from, n) + dots, short)
    }

    /** `text-wrap: pretty` : seulement si la dernière ligne est trop courte ([SHORT]). */
    private fun pretty(greedy: List<Int>, width: Float): List<Int> {
        val lastFrom = greedy[greedy.size - 2]
        if (trimmed(lastFrom, text.length) >= width * SHORT) return greedy
        val head = greedy.dropLast(4)
        val start = head.lastOrNull() ?: 0
        val count = min(4, greedy.size)
        val floor = tightest(count, width, start)
        var best = breaks(width, start)
        var w = width
        while (w >= floor) {
            val b = breaks(w, start)
            if (b.size != count) break
            best = b
            if (trimmed(b[b.size - 2], text.length) >= width * SHORT) break
            w -= 2 * dp
        }
        return head + best
    }

    /** Le mot le plus long : la largeur sous laquelle un texte se casse. */
    fun longest(): Float {
        var from = 0
        var m = 0f
        for (s in stops) { m = max(m, trimmed(from, s)); from = s }
        return m
    }

    /** Le plus long mot fait de lettres : lui ne se coupe jamais. Une adresse, une empreinte peuvent l'être. */
    fun longestWord(): Float {
        var from = 0
        var m = 0f
        for (s in stops) { if ((from until s).none { text[it].isDigit() || text[it] in "/@_" }) m = max(m, trimmed(from, s)); from = s }
        return m
    }
}

/** Marque les morceaux entre `*` en gras, comme dans les catalogues. */
private fun parse(s: String): Pair<String, BooleanArray?> {
    if ('*' !in s) return s to null
    val out = StringBuilder()
    val on = ArrayList<Boolean>()
    var bold = false
    for (c in s) if (c == '*') bold = !bold else { out.append(c); on += bold }
    return out.toString() to on.toBooleanArray()
}

/** De quoi écrire un mot dans un dessin, hors d'un [KText] (la manette à l'écran) : [px], sa taille en pixels. */
fun wordPaint(context: Context, px: Float, weight: Int): TextPaint = TextPaint(Paints.of(context, KnStyle.body(16f, weight), px, weight))

/** Un texte posé : [lines], sa largeur et sa hauteur en pixels ; [cut] : abrégé par « … » ; [broken] : un mot coupé en deux ; [scale] : sa taille, 1 pour celle demandée. */
data class Drawn(val lines: Int, val width: Float, val height: Float, val cut: Boolean, val broken: Boolean, val scale: Float)
val DrawnText = androidx.compose.ui.semantics.SemanticsPropertyKey<() -> Drawn>("DrawnText")

private class TextState(given: Laid, val wrap: Wrap, val max: Int, val align: Int, private val fit: Boolean, private val smaller: (Float) -> Laid) : MeasurePolicy {
    /** Le texte posé ; rapetissé s'il ne tenait pas ([smaller]). */
    var laid = given
        private set
    private val full = given
    var lines: List<Line> = emptyList()
    private var at = -1

    private fun lay(width: Int) {
        if (width != at) laid = full
        if (width != at && fit && width != Constraints.Infinity) {
            // Les largeurs d'une police ne suivent pas exactement sa taille : on réessaie jusqu'à ce que rien ne soit abrégé.
            var k = 1f
            // Deux lignes permises : il se resserre d'abord un peu pour tenir sur une.
            val alone = if (max == 1) 1f else width / full.lines(1e7f, Wrap.Plain, 1)[0].width
            if (alone < 1f && alone > 0.84f) laid = smaller(alone * 0.985f)
            while (k > LEAST && laid.shortened(width + 0.5f, wrap, max)) { k = (if (max == 1) k * (width / laid.lines(1e7f, Wrap.Plain, 1)[0].width).coerceAtMost(1f) * 0.99f else k * 0.93f).coerceAtLeast(LEAST); laid = smaller(k) }
        }
        // Un mot plus large que sa place rapetisse, il ne se coupe pas.
        if (width != at && max > 1 && width in 1 until Constraints.Infinity) {
            var n = 0
            while (n++ < 4 && laid.longestWord() > width + 0.5f && laid.style.size > full.style.size * LEAST) laid = smaller((laid.style.size / full.style.size * width / laid.longestWord() * 0.99f).coerceAtLeast(LEAST))
        }
        if (width != at) { lines = laid.lines(if (width == Constraints.Infinity) 1e7f else width.toFloat() + 0.5f, wrap, max); at = width }
    }

    override fun MeasureScope.measure(measurables: List<Measurable>, constraints: Constraints): MeasureResult {
        lay(constraints.maxWidth)
        // Au point le plus proche : arrondir toujours vers le haut décale une rangée entière sur une télé (un pixel par point).
        val w = lines.maxOf { it.width }.roundToInt().coerceIn(constraints.minWidth, constraints.maxWidth)
        val h = (lines.size * laid.line).roundToInt().coerceIn(constraints.minHeight, constraints.maxHeight)
        val first = laid.baseline.roundToInt()
        return layout(w, h, mapOf<AlignmentLine, Int>(FirstBaseline to first, LastBaseline to ((lines.size - 1) * laid.line + laid.baseline).roundToInt())) {}
    }

    /** Ce qui est vraiment à l'écran, pour les essais : lignes, largeur, et si le texte est abrégé. */
    fun drawn() = Drawn(lines.size, lines.maxOfOrNull { it.width } ?: 0f, lines.size * laid.line, lines.any { it.runs.firstOrNull()?.let { r -> it.text !== laid.text && r.from == 0 } == true }, max > 1 && at > 0 && laid.longestWord() > at + 0.5f, laid.style.size / full.style.size)

    override fun IntrinsicMeasureScope.maxIntrinsicWidth(measurables: List<IntrinsicMeasurable>, height: Int) = laid.lines(1e7f, Wrap.Plain, max).maxOf { it.width }.roundToInt()
    override fun IntrinsicMeasureScope.minIntrinsicWidth(measurables: List<IntrinsicMeasurable>, height: Int) = if (max == 1) maxIntrinsicWidth(measurables, height) else ceil(laid.longest()).toInt()
    override fun IntrinsicMeasureScope.minIntrinsicHeight(measurables: List<IntrinsicMeasurable>, width: Int) = (laid.lines(if (width == Constraints.Infinity) 1e7f else width + 0.5f, wrap, max).size * laid.line).roundToInt()
    override fun IntrinsicMeasureScope.maxIntrinsicHeight(measurables: List<IntrinsicMeasurable>, width: Int) = minIntrinsicHeight(measurables, width)
}

/**
 * Un texte de la 0.90. `*mot*` : en gras. [color] : celle du thème d'office. [shaded] : l'ombre des textes posés sur
 * l'image de l'ordinateur, en sombre. [fit] : trop long pour sa place, il rapetisse avant d'être abrégé. [spoken] : ce que dit le lecteur d'écran, si ce n'est pas le texte ; vide : rien.
 */
@Composable
fun KText(
    text: String, style: KnStyle, modifier: Modifier = Modifier, color: Color = Color.Unspecified, wrap: Wrap = Wrap.Pretty, maxLines: Int = Int.MAX_VALUE,
    align: Int = -1, bold: Int = 620, title: Boolean = false, spoken: String? = null, shaded: Boolean = true, fit: Boolean = false,
) {
    val palette = LocalCristal.current
    val context = LocalContext.current
    val density = LocalDensity.current
    val state = remember(text, style, wrap, maxLines, align, bold, density, fit) {
        val (s, marks) = parse(text)
        TextState(Laid(s, marks, style, density, context, bold), wrap, maxLines, align, fit) { k -> Laid(s, marks, style.copy(size = style.size * k), density, context, bold) }
    }
    val ink = color.takeOrElse { palette.text }
    val shade = shaded && palette.overPicture && palette.dark
    val said = spoken ?: state.laid.said
    Layout(
        modifier.drawBehind {
            val l = state.laid
            drawIntoCanvas { c ->
                val n = c.nativeCanvas
                for ((i, line) in state.lines.withIndex()) {
                    val x0 = when (align) { 0 -> (size.width - line.width) / 2; 1 -> size.width - line.width; else -> 0f }
                    // La ligne de base tombe sur un pixel entier.
                    val y = (i * l.line + l.baseline).roundToInt().toFloat()
                    for (r in line.runs) {
                        if (shade) {
                            // L'ombre seule, sous des lettres presque transparentes : avec la texture, elle prendrait leur couleur.
                            r.paint.shader = null
                            r.paint.color = 0x01000000
                            r.paint.setShadowLayer(14 * density.density * SHADOW, 0f, density.density, SHADE)
                            n.drawText(line.text, r.from, r.to, x0 + r.x, y, r.paint)
                            r.paint.clearShadowLayer()
                        }
                        r.paint.color = ink.toArgb()
                        r.paint.shader = Paints.even(r.paint.color)
                        n.drawText(line.text, r.from, r.to, x0 + r.x, y, r.paint)
                    }
                }
            }
        }.then(if (said.isEmpty()) Modifier.clearAndSetSemantics {} else Modifier.semantics { this.text = AnnotatedString(said); this[DrawnText] = state::drawn; if (title) heading() }),
        measurePolicy = state,
    )
}

private const val THIN = '\u2009'
/** En cadratins. */
/** La part de la largeur sous laquelle Chrome juge une dernière ligne trop courte. */
private const val SHORT = 0.23f
private const val THIN_WIDTH = 0.105f
/** Ce qu'un texte peut perdre de sa taille avant de se couper. */
private const val LEAST = 0.62f
private const val SHADE = 0x7305070A
/** Flou d'Android pour un flou de CSS : l'écart type vaut la moitié du second, et 0,577 fois le premier. */
private const val SHADOW = 0.5f / 0.57735f

/** La largeur d'un texte sur une ligne, en points : pour une mise en page qui en a besoin d'avance. */
fun textWidth(context: Context, density: Density, text: String, style: KnStyle): Float {
    val (s, marks) = parse(text)
    return Laid(s, marks, style, density, context, 620).lines(1e7f, Wrap.Plain, 1)[0].width / density.density
}

/** Une largeur en caractères, comme `56ch` : celle du zéro. */
@Composable
fun chars(n: Int, size: Float): Dp {
    val context = LocalContext.current
    val density = LocalDensity.current
    return remember(size, density) { textWidth(context, density, "0", KnStyle.body(size)) * n }.dp
}

@Composable
internal fun Gap() = Spacer(Modifier)
