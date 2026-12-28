package fr.leslignesclaires.kybernow.ui.cristal

import android.graphics.BlurMaskFilter
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.PaintingStyle
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Motion
import kotlin.math.max
import kotlin.math.roundToInt

/*
 * Les six gestes de la 0.90 dans Compose (docs/mouvement.md). Le plan est fait une fois par geste (Front.kt) ; ensuite
 * une seule valeur avance, l'heure du geste, lue au moment de dessiner : rien ne se recompose pendant une animation.
 *
 *     Surface45(shown = menu, from = cadre) { Lignes() }      ouvrir et fermer
 *     Modifier.arrives()                                       arrive au passage du front
 *     Page(page, back) { … }                                   passer
 *     Unfold(open) { … }                                       déplier
 *     ChoiceRow                                                repère
 *     Modifier.listItem(i, since)                              cascade
 */

/** L'heure d'un geste, en millisecondes depuis son départ. Lue dans le dessin seulement. */
@Stable
class GestureClock(frozen: Double?) {
    var ms by mutableDoubleStateOf(frozen ?: 0.0)
        internal set
}

/** Fait avancer [clock] pendant [length] ms. Figée dans la vitrine. */
private suspend fun run(clock: GestureClock, length: Double, frozen: Double?) {
    if (frozen != null) { clock.ms = frozen; return }
    val start = withFrameNanos { it }
    clock.ms = 0.0
    while (clock.ms < length) clock.ms = withFrameNanos { (it - start) / 1e6 }
}

/** Le front en cours d'une surface, pour ses éléments. */
@Stable
class FrontMoment internal constructor(internal val front: Front, internal val clock: GestureClock) {
    internal var surface: LayoutCoordinates? = null
}

private val LocalFront = compositionLocalOf<FrontMoment?> { null }

/** Un élément d'une surface : il paraît quand le front passe. */
fun Modifier.arrives(): Modifier = composed {
    val moment = LocalFront.current ?: return@composed this
    val density = androidx.compose.ui.platform.LocalDensity.current.density
    val place = remember(moment) { arrayOfNulls<Entrance>(1) }
    onPlaced { c ->
        val s = moment.surface
        if (s != null && s.isAttached && place[0] == null) {
            val o = s.localPositionOf(c, Offset.Zero)
            place[0] = moment.front.item(Area(o.x / density.toDouble(), o.y / density.toDouble(), c.size.width / density.toDouble(), c.size.height / density.toDouble()))
        }
    }.graphicsLayer {
        val ms = moment.clock.ms
        val e = place[0] ?: return@graphicsLayer
        val p = e.at(ms)
        alpha = p.toFloat()
        translationX = (e.dx * (1 - p)).toFloat() * density
        translationY = (e.dy * (1 - p)).toFloat() * density
    }
}

/** Découpe une surface par son front, et mène le trait de lumière. [distance] en points. */
private fun ContentDrawScope.drawFront(front: Front, ms: Double, beam: androidx.compose.ui.graphics.Color, sheath: androidx.compose.ui.graphics.Color, shape: CutShape) {
    val u = density
    val d = (front.distance(ms) * u).toFloat()
    val c = (front.chamfer * u).toFloat()
    val w = size.width
    val h = size.height
    val cut = Path().apply {
        if (front.fromEnd) { moveTo(w, h - c); lineTo(w, h - d); lineTo(w - d, h); lineTo(w - c, h) } else { moveTo(0f, 0f); lineTo(d, 0f); lineTo(0f, d) }
        close()
    }
    clipPath(cut) {
        this@drawFront.drawContent()
        val a = front.fade(ms).toFloat()
        if (!front.opening || a <= 0f) return@clipPath
        val outline = shape.createOutline(size, layoutDirection, this)
        val edge = Path().apply { when (outline) { is Outline.Rounded -> addRoundRect(outline.roundRect); is Outline.Generic -> addPath(outline.path); is Outline.Rectangle -> addRect(outline.rect) } }
        clipPath(edge) {
            val e = d - 2 * Motion.frontInset.toFloat() * u
            val far = 60 * u
            val (p, q) = if (front.fromEnd) Offset(w + far, h - e - far) to Offset(w - e - far, h + far) else Offset(e + far, -far) to Offset(-far, e + far)
            fun light(color: androidx.compose.ui.graphics.Color, spread: Float, blur: Float, alpha: Float) = drawIntoCanvas {
                val paint = Paint().apply { this.color = color.copy(alpha = alpha * a); style = PaintingStyle.Stroke; strokeWidth = (Motion.frontThickness.toFloat() + 2 * spread) * u }
                if (blur > 0) paint.asFrameworkPaint().maskFilter = BlurMaskFilter((blur * u / 2 - 0.5f) / 0.57735f, BlurMaskFilter.Blur.NORMAL)
                it.drawLine(p, q, paint)
            }
            light(sheath, 4f, 34f, 0.45f)
            light(sheath, 1f, 10f, 1f)
            light(beam, 0f, 0f, 1f)
        }
    }
}

/** Les cadres des commandes qui ouvrent une surface, par nom, dans la fenêtre. */
@Stable class Commands { internal val at = HashMap<String, Rect>(); operator fun get(name: String): Rect? = at[name] }
val LocalCommands = staticCompositionLocalOf { Commands() }

/** La commande d'une surface : elle dit d'où elle naît. */
fun Modifier.command(name: String): Modifier = composed {
    val c = LocalCommands.current
    onGloballyPositioned { c.at[name] = it.boundsInRoot() }
}

/**
 * Une surface qui naît de sa commande : menu, feuille, panneau, avis. Montée tant qu'elle se voit, retirée après sa
 * fermeture ; rouverte pendant qu'elle se ferme, elle repart d'où elle est. Elle répond dès le premier instant.
 *
 * [from] : le cadre de la commande dans la fenêtre, lu au départ du geste.
 */
@Composable
fun Surface45(
    shown: Boolean, modifier: Modifier = Modifier, from: () -> Rect? = { null }, shape: CutShape = CutShape(KnTokens.Radius.card),
    onGone: () -> Unit = {}, content: @Composable () -> Unit,
) {
    val reduced = LocalReduced.current
    val frozen = LocalFrozen.current
    val density = androidx.compose.ui.platform.LocalDensity.current
    val palette = LocalCristal.current
    var mounted by remember { mutableStateOf(shown) }
    if (shown && !mounted) mounted = true
    if (!mounted) return
    val clock = remember { GestureClock(frozen) }
    var front by remember { mutableStateOf<Front?>(null) }
    var moment by remember { mutableStateOf<FrontMoment?>(null) }
    var size by remember { mutableStateOf(IntSize.Zero) }
    val coords = remember { arrayOfNulls<LayoutCoordinates>(1) }
    val gone by rememberUpdatedState(onGone)
    val source by rememberUpdatedState(from)

    LaunchedEffect(shown, size != IntSize.Zero) {
        if (size == IntSize.Zero) return@LaunchedEffect
        if (reduced) {
            run(clock, if (shown) Motion.reducedOpen else Motion.reducedClose, frozen)
            if (!shown) { mounted = false; gone() }
            return@LaunchedEffect
        }
        val u = density.density.toDouble()
        val box = coords[0]?.takeIf { it.isAttached }?.boundsInRootUnclipped()
        val c = source()?.let { r -> box?.let { b -> Area((r.left - b.left) / u, (r.top - b.top) / u, r.width / u, r.height / u) } }
        val here = front?.resume(clock.ms)
        // Un coin coupé en haut à gauche est déjà dans la surface : le front, lui, finit dans l'angle.
        val co = if (shape.top) 0.0 else shape.chamfer.value.toDouble()
        val f = if (shown) Front.open(size.width / u, size.height / u, co, c, here) else Front.close(size.width / u, size.height / u, co, c, here)
        clock.ms = frozen ?: 0.0
        // Une reprise ne rejoue pas l'arrivée des éléments.
        moment = if (shown && here == null) FrontMoment(f, clock).also { it.surface = coords[0] } else null
        front = f
        run(clock, if (moment == null) f.duration else max(f.duration, f.duration * Motion.itemsDelayShare + Motion.itemsDuration), frozen)
        if (frozen != null) return@LaunchedEffect
        if (shown) { front = null; moment = null } else { mounted = false; front = null; gone() }
    }

    Box(
        modifier
            .onPlaced { coords[0] = it; if (it.size != size) size = it.size }
            .then(if (shown) Modifier else Modifier.clearAndSetSemantics { })
            .graphicsLayer {
                val f = front
                alpha = when {
                    reduced -> (clock.ms / (if (shown) Motion.reducedOpen else Motion.reducedClose)).coerceIn(0.0, 1.0).toFloat().let { if (shown) it else 1 - it }
                    f == null -> if (size == IntSize.Zero || (!shown)) 0f else 1f
                    f.opening -> 1f
                    else -> f.fade(clock.ms).toFloat()
                }
            }
            .drawWithContent {
                val f = front
                if (f == null || reduced) drawContent() else drawFront(f, clock.ms, palette.beam, palette.sheath, shape)
            },
    ) {
        CompositionLocalProvider(LocalFront provides moment, content = content)
    }
}

private fun LayoutCoordinates.boundsInRootUnclipped(): Rect {
    var root: LayoutCoordinates = this
    while (root.parentLayoutCoordinates != null) root = root.parentLayoutCoordinates!!
    val o = root.localPositionOf(this, Offset.Zero)
    return Rect(o, Size(size.width.toFloat(), size.height.toFloat()))
}

// Passer

/** Où en est l'arrivée d'une page, pour ses blocs. */
@Stable class PageMoment internal constructor(internal val clock: GestureClock, internal val back: Boolean)
private val LocalPage = compositionLocalOf<PageMoment?> { null }

/**
 * Une page qui en remplace une autre : l'ancienne part, la surface prend sa taille, la nouvelle arrive du côté où l'on
 * va. [back] : on revient. Les blocs de la page portent [pageItem].
 */
@Composable
fun <T : Any> Page(page: T, back: Boolean = false, modifier: Modifier = Modifier, content: @Composable (T) -> Unit) {
    val reduced = LocalReduced.current
    val frozen = LocalFrozen.current
    var shown by remember { mutableStateOf(page) }
    var leaving by remember { mutableStateOf<T?>(null) }
    var moment by remember { mutableStateOf<PageMoment?>(null) }
    val from = remember { IntArray(2) }
    val now = remember { IntArray(2) }
    if (shown != page) {
        // Dans la même composition : ni une image avec la nouvelle page posée d'avance, ni une avec l'ancienne en trop.
        leaving = if (reduced) null else shown
        moment = if (reduced) null else PageMoment(GestureClock(frozen), back)
        from[0] = now[0]; from[1] = now[1]
        shown = page
    }
    val m = moment
    LaunchedEffect(m) {
        if (m == null) return@LaunchedEffect
        run(m.clock, Motion.swapEnterDelay + Motion.cascadeMaxDelay + Motion.cascadeDuration, frozen)
        if (frozen == null) { moment = null; leaving = null }
    }
    val u = androidx.compose.ui.platform.LocalDensity.current.density
    Box(modifier.layout { measurable, constraints ->
        val p = measurable.measure(constraints)
        val t = if (m == null) 1.0 else Motion.swapCurve.at(m.clock.ms / Motion.swapDuration)
        fun size(a: Int, b: Int) = if (m == null || a == 0 || !swapGrows(a / u.toDouble(), b / u.toDouble())) b else (a + (b - a) * t).roundToInt()
        val w = size(from[0], p.width)
        val h = size(from[1], p.height)
        now[0] = w; now[1] = h
        layout(w.coerceIn(constraints.minWidth, constraints.maxWidth), h.coerceIn(constraints.minHeight, constraints.maxHeight)) { p.place(0, 0) }
    }) {
        key(shown) { CompositionLocalProvider(LocalPage provides m) { content(shown) } }
        val old = leaving
        if (old != null && m != null) Box(
            Modifier.matchParentSizeLoose().graphicsLayer {
                val (a, x) = swapLeaving(m.clock.ms, m.back)
                alpha = a.toFloat()
                translationX = x.toFloat() * u
            }.clearAndSetSemantics { },
        ) { key(old) { CompositionLocalProvider(LocalPage provides null) { content(old) } } }
    }
}

/** La page qui part garde sa taille et ne compte pas dans celle de la surface. */
private fun Modifier.matchParentSizeLoose() = layout { measurable, constraints ->
    val p = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
    layout(0, 0) { p.place(0, 0) }
}

/** Le bloc de rang [index] d'une [Page]. */
fun Modifier.pageItem(index: Int): Modifier = composed {
    val m = LocalPage.current ?: return@composed this
    val e = remember(m, index) { swapItem(index, m.back) } ?: return@composed this
    entrance(e, m.clock)
}

private fun Modifier.entrance(e: Entrance, clock: GestureClock) = graphicsLayer {
    val p = e.at(clock.ms)
    alpha = p.toFloat()
    translationX = (e.dx * (1 - p)).toFloat() * density
}

// Déplier

/** Un détail qui se déplie en hauteur ; son opacité suit la part découverte. Replié, il ne compte ni ne se lit. */
@Composable
fun Unfold(open: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val still = LocalReduced.current || LocalFrozen.current != null
    val part by animateFloatAsState(
        if (open) 1f else 0f,
        if (still) snap() else tween((if (open) Motion.expandOpen else Motion.expandClose).toInt(), easing = if (open) Motion.expandOpenCurve else Motion.expandCloseCurve),
        label = "deplie",
    )
    var there by remember { mutableStateOf(open) }
    if (open) there = true else if (part == 0f && there) there = false
    if (!there) return
    Box(
        modifier.clipToBounds().layout { m, c ->
            val p = m.measure(c.copy(minHeight = 0))
            layout(p.width, (p.height * part).roundToInt()) { p.place(0, 0) }
        }.graphicsLayer { alpha = part }.then(if (open) Modifier else Modifier.clearAndSetSemantics { }),
    ) { content() }
}

// Cascade

/** Une liste ou des résultats qui arrivent : une horloge pour toute la liste. */
@Composable
fun rememberCascade(key: Any?): GestureClock {
    val frozen = LocalFrozen.current
    val still = LocalReduced.current
    val clock = remember(key) { GestureClock(frozen ?: if (still) AT_REST else null) }
    LaunchedEffect(clock) { if (!still) run(clock, Motion.cascadeMaxDelay + Motion.cascadeDuration, frozen) }
    return clock
}

fun Modifier.listItem(index: Int, clock: GestureClock): Modifier {
    val e = cascadeItem(index) ?: return this
    return entrance(e, clock)
}
