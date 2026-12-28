package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.command
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.shade
import fr.leslignesclaires.kybernow.ui.cristal.sideFor
import fr.leslignesclaires.kybernow.ui.cristal.texts

/** La jaquette d'un titre : deux sur trois, ou carrée pour une app. [off] : l'ordinateur dort. */
@Composable
fun Cover(t: Title, modifier: Modifier = Modifier, radius: Dp = 9.dp, off: Boolean = false, shaded: Boolean = true) {
    val r = if (t.app) 0.dp else radius
    val shape = if (t.app) RoundedCornerShape(22) else RoundedCornerShape(r)
    Box(
        modifier.aspectRatio(if (t.app) 1f else 2f / 3f)
            .then(if (shaded) Modifier.shade(Color(0x5205070A), 22.dp, 8.dp, shape = CutShape(r, part = if (t.app) 0.22f else 0f)) else Modifier)
            .drawWithContent {
                drawContent()
                val w = 1.dp.toPx()
                val c = (if (t.app) size.width * 0.22f else r.toPx()) - w / 2
                drawRoundRect((if (off) Color(0xFF9E9E9E) else Color.White).copy(alpha = 0.16f), Offset(w / 2, w / 2), Size(size.width - w, size.height - w), CornerRadius(c), Stroke(w))
            }
            .clip(shape).then(Modifier.ground(Color(0xFF10151C), CutShape(0.dp))),
    ) {
        if (t.cover != null) Image(t.cover, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop, colorFilter = if (off) asleep else null, filterQuality = FilterQuality.High)
        else KText(t.name, KnStyle(false, 700, 112f, 13f, 0.96f, -0.02f), Modifier.align(Alignment.BottomStart).padding(7.dp), Color.White, Wrap.Balance, spoken = "")
    }
}

/** Un filet clair autour d'une petite jaquette posée sur une image. */
internal fun Modifier.ring(radius: Dp) = drawWithContent {
    drawContent()
    val w = 1.dp.toPx()
    drawRoundRect(Color.White.copy(alpha = 0.2f), Offset(-w / 2, -w / 2), Size(size.width + w, size.height + w), CornerRadius(radius.toPx() + w / 2), Stroke(w))
}

/** `grayscale(.75) brightness(.62)` : les titres d'un ordinateur qui dort. */
internal val asleep = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.25f); timesAssign(ColorMatrix().apply { setToScale(0.62f, 0.62f, 0.62f, 1f) }) })

class ShelfActions(val open: (Title) -> Unit = {}, val favorite: (Title) -> Unit = {}, val all: () -> Unit = {})

/** « Jeux et apps », au téléphone. */
@Composable
fun PhoneShelf(item: StageItem, a: ShelfActions, modifier: Modifier = Modifier) {
    val shelf = item.shelf ?: return
    val t = texts()
    val p = LocalCristal.current
    if (shelf == Shelf.Empty) return Column(
        modifier.padding(start = 20.dp, end = 20.dp, top = 22.dp).fillMaxWidth().ground(p.background.copy(alpha = 0.46f), CutShape(14.dp), p.line).padding(horizontal = 20.dp, vertical = 18.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        KText(t.link("titles.vide.0"), KnStyle.body(16f, 620), align = 0)
        KText(t.link("titles.vide.1", "n" to item.name), KnStyle.body(15f), Modifier.padding(top = 4.dp), p.muted, Wrap.Balance, align = 0)
    }
    val list = (shelf as? Shelf.Titles)?.list.orEmpty()
    val name = t.link(if (list.isNotEmpty() && list.all { it.app }) "titles.apps" else "titles.mixte")
    Column(modifier.semantics { contentDescription = name }) {
        val head = @Composable { all: Boolean ->
            Row(Modifier.fillMaxWidth().height(44.dp).padding(horizontal = 20.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                KText(name, KnStyle(false, 620, 100f, 17f, 1.06f), title = true)
                if (all) Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                    KText(t.link("titles.tout"), KnStyle.body(15f, 550), color = p.muted)
                    Picto(KnTokens.Icons.suite, sideFor(12f), color = p.muted)
                }
            }
        }
        if (item.friend) head(false) else Pressable(a.all, Modifier.command("tout"), enabled = shelf != Shelf.Reading, focus = FocusLook(gap = (-4).dp)) { head(true) }
        if (shelf == Shelf.Reading) return@Column Reading(t.link("titles.lecture", "n" to item.name))
        val off = !item.alive
        // Un carré d'app se centre sur les jaquettes, s'il y en a.
        val drop = if (list.take(8).any { !it.app }) 20.5.dp else 0.dp
        LazyRow(state = rememberLazyListState(), contentPadding = PaddingValues(20.dp, 4.dp, 20.dp, 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Top) {
            itemsIndexed(list.take(8), key = { _, x -> x.id }) { i, x ->
                Box(Modifier.width(82.dp).then(if (x.app) Modifier.padding(top = drop) else Modifier)) {
                    Pressable({ a.open(x) }, Modifier.fillMaxWidth(), label = (if (i == 0) t.link("titles.reprendre") + ", " else "") + x.name + if (x.favorite) ", " + t.link("titles.favori") else "", onLongClick = if (item.friend) null else ({ a.favorite(x) }), focus = FocusLook(11.dp, 4.dp)) {
                        Cover(x, radius = 8.dp, off = off)
                    }
                    val e = if (x.app) (-3).dp else 6.dp
                    if (i == 0) Box(Modifier.offset(e, e).size(28.dp).ground(p.fill, CutShape(6.dp, square = true)), Alignment.Center) { Picto(KnTokens.Icons.lire, sideFor(13f), color = p.onFill, filled = true) }
                    if (x.favorite) Box(Modifier.align(Alignment.TopEnd).offset(-e, e).size(24.dp).ground(Color(0x9E05070A), CutShape(6.dp)), Alignment.Center) { Picto(KnTokens.Icons.etoile, sideFor(12f), color = Color.White, filled = true) }
                }
            }
        }
    }
}

/** Les titres se lisent : cinq places qui respirent. */
@Composable
private fun Reading(said: String) {
    val p = LocalCristal.current
    val frozen = LocalFrozen.current
    val still = LocalReduced.current
    val pulse = if (frozen == null && !still) rememberInfiniteTransition(label = "lecture") else null
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, top = 4.dp, bottom = 14.dp).wrapContentWidth(Alignment.Start, unbounded = true).semantics { contentDescription = said; liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(10.dp)) {
        for (i in 0 until 5) {
            val a = pulse?.animateFloat(1f, 0.42f, infiniteRepeatable(tween(1100), RepeatMode.Reverse, androidx.compose.animation.core.StartOffset(if (i % 3 == 2) 360 else if (i % 2 == 1) 180 else 0)), label = "lecture")
            Box(Modifier.size(82.dp, 123.dp).graphicsLayer { alpha = a?.value ?: LIT[i % LIT.size] }.ground(p.wash(0.09f), CutShape(9.dp), p.line))
        }
    }
}

/** L'instant où la maquette est photographiée. */
private val LIT = floatArrayOf(0.46f, 0.56f, 0.72f, 0.56f, 0.46f)
