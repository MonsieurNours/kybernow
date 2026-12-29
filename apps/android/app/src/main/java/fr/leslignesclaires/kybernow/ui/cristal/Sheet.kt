package fr.leslignesclaires.kybernow.ui.cristal

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import kotlinx.coroutines.launch
import kotlin.math.max
import kotlin.math.roundToInt

/** Le voile sous une surface : il s'assombrit avec elle, et la ferme quand on le touche. */
@Composable
fun BoxScope.Veil(shown: Boolean, onDismiss: (() -> Unit)?, label: String = "", clear: Boolean = false) {
    val still = LocalReduced.current || LocalFrozen.current != null
    val a by animateFloatAsState(if (shown) 1f else 0f, if (still) snap() else tween(if (shown) 200 else 170), label = "voile")
    if (a == 0f && !shown) return
    val dark = LocalCristal.current.dark
    Box(
        Modifier.matchParentSize()
            .drawBehind { if (!clear) drawRect(Color(0xFF05070A).copy(alpha = (if (dark) 0.64f else 0.58f) * a)) }
            // Pas une commande pour la télécommande ni pour le lecteur d'écran : Retour et le bouton de fermeture suffisent.
            .focusProperties { canFocus = false }
            .clickable(remember { androidx.compose.foundation.interaction.MutableInteractionSource() }, null, enabled = shown) { onDismiss?.invoke() }
            .semantics(mergeDescendants = true) {},
    )
}

/**
 * Une feuille au bas de l'écran (téléphone) : elle naît du bouton touché, se tire vers le bas pour la fermer, et défile
 * quand elle est plus haute que l'écran. [name] : ce qu'annonce le lecteur d'écran. [bottom] : la barre du système.
 */
@Composable
fun BoxScope.Sheet(
    shown: Boolean, name: String, onDismiss: () -> Unit, modifier: Modifier = Modifier, from: () -> Rect? = { null }, spacing: Dp = 14.dp, side: Dp = 22.dp, bottom: Dp = 0.dp, top: Dp = 48.dp,
    dismissible: Boolean = true, full: Boolean = false, content: @Composable ColumnScope.() -> Unit,
) {
    Veil(shown, if (dismissible) onDismiss else null)
    BackHandler(shown && dismissible, onDismiss)
    val scope = rememberCoroutineScope()
    val drag = remember { Animatable(0f) }
    var height by remember { mutableFloatStateOf(0f) }
    val first = remember { FocusRequester() }
    LaunchedEffect(shown) { if (shown) { drag.snapTo(0f); runCatching { first.requestFocus() } } }
    val u = LocalDensity.current.density
    val state = rememberDraggableState { d -> scope.launch { val y = drag.value + d; drag.snapTo(if (y > 0) y else drag.value + d * 0.18f) } }
    Tinted(LocalCristal.current.solid) {
        val p = LocalCristal.current
        // La feuille naît du bas de l'écran, à l'aplomb du bouton touché.
        Window(shown, modifier.align(Alignment.BottomCenter)) { Surface45(
            shown, Modifier.padding(top = top).widthIn(max = 560.dp).fillMaxWidth().offset { IntOffset(0, drag.value.roundToInt()) }.onSizeChanged { height = it.height.toFloat() },
            from = { from()?.let { r -> Rect(r.left, 1e5f, r.right, 1e5f) } }, shape = CutShape(24.dp),
        ) {
            Box(Modifier.semantics { paneTitle = name }.sheetGround(p.surface, p.line)) {
                val scroll = rememberScrollState()
                Column(
                    Modifier.fillMaxWidth().then(if (full) Modifier else Modifier.verticalScroll(scroll)).focusRequester(first).focusGroup()
                        .padding(PaddingValues(side, 34.dp, side, max(36f, bottom.value + 16f).dp)),
                    Arrangement.spacedBy(spacing), content = content,
                )
                if (dismissible) Box(
                    Modifier.fillMaxWidth().height(34.dp).draggable(state, Orientation.Vertical, onDragStopped = { v ->
                        if (drag.value > 110 * u || v > 550 * u) onDismiss() else drag.animateTo(0f, tween(240, easing = KnTokens.Curves.out))
                    }),
                ) { Spacer(Modifier.align(Alignment.TopCenter).padding(top = 10.dp).size(38.dp, 5.dp).ground(p.lineStrong, CutShape(3.dp))) }
            }
        } }
    }
}

/** Coins du haut arrondis, bord fin tout autour ; le bas sort de l'écran avec le geste, jamais un vide dessous. */
private fun Modifier.sheetGround(fill: Color, line: Color) = drawBehind {
    val r = CornerRadius(24.dp.toPx())
    val path = Path().apply { addRoundRect(RoundRect(Rect(Offset.Zero, size), r, r, CornerRadius.Zero, CornerRadius.Zero)) }
    drawPath(path, fill)
    drawRect(fill, Offset(0f, size.height), Size(size.width, 120.dp.toPx()))
    val w = 1.dp.toPx()
    val e = CornerRadius(r.x - w / 2)
    drawPath(Path().apply { addRoundRect(RoundRect(Rect(w / 2, w / 2, size.width - w / 2, size.height - w / 2), e, e, CornerRadius.Zero, CornerRadius.Zero)) }, line, style = Stroke(w))
}

/** Un mot bref, toujours sombre, quel que soit le thème. */
@Composable
fun Notice(text: String, modifier: Modifier = Modifier, icon: String = KnTokens.Icons.ok, warning: Boolean = false, size: Float = if (LocalTv.current) 28f else 16f) {
    val tv = LocalTv.current
    val night = LocalCristal.current.copy(dark = true, overPicture = false)
    Tinted(night) {
        Row(
            modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }.ground(night.surface, CutShape(if (tv) 20.dp else KnTokens.Radius.window), night.lineStrong)
                .heightIn(min = if (tv) 84.dp else 48.dp).padding(start = if (tv) 28.dp else 16.dp, end = if (tv) 36.dp else 20.dp, top = 10.dp, bottom = 10.dp),
            Arrangement.spacedBy(if (tv) 20.dp else 12.dp), Alignment.CenterVertically,
        ) {
            Picto(icon, sideFor(size), color = if (warning) night.warn else night.accent)
            KText(text, KnStyle.body(size, 550), Modifier.weight(1f, fill = false), night.text)
        }
    }
}

/**
 * Une rangée dont les éléments se partagent la place libre à parts égales (`flex: 1 1 auto`). Trop étroite pour leurs
 * noms (petit écran, textes agrandis) : ils passent l'un sous l'autre.
 */
@Composable
fun ShareRow(modifier: Modifier = Modifier, spacing: Dp = 8.dp, content: @Composable () -> Unit) {
    Layout(content, modifier) { all, c ->
        val gap = spacing.roundToPx()
        val natural = all.map { it.maxIntrinsicWidth(Constraints.Infinity) }
        val sum = natural.sum() + gap * (all.size - 1).coerceAtLeast(0)
        if (sum > c.maxWidth && all.size > 1) {
            val placed = all.map { it.measure(Constraints.fixedWidth(c.maxWidth)) }
            return@Layout layout(c.maxWidth, placed.sumOf { it.height } + gap * (placed.size - 1)) { var y = 0; for (q in placed) { q.place(0, y); y += q.height + gap } }
        }
        val more = if (all.isEmpty()) 0f else (c.maxWidth - sum) / all.size.toFloat()
        var x = 0f
        val at = natural.map { w -> (x.roundToInt() to (x + w + more).roundToInt()).also { x += w + more + gap } }
        val h = all.maxOfOrNull { it.minIntrinsicHeight(Constraints.Infinity) } ?: 0
        val placed = all.mapIndexed { i, m -> m.measure(Constraints(minWidth = at[i].second - at[i].first, maxWidth = at[i].second - at[i].first, minHeight = h)) }
        layout(c.maxWidth, placed.maxOfOrNull { it.height } ?: 0) { placed.forEachIndexed { i, q -> q.place(at[i].first, 0) } }
    }
}
