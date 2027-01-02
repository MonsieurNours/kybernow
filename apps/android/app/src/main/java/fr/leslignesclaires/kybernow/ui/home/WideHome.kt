package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.layout.layout
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.account.signInLabel
import fr.leslignesclaires.kybernow.ui.cristal.Picture
import fr.leslignesclaires.kybernow.ui.cristal.ChoiceRow
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.MiniStele
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.command
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.shade
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.abs

/** Les cotes d'un accueil large, prises aux maquettes (`bienvenue.tab.h`, `.tabp.h`, `.couche.h`) ; sans titres, celles d'un ordinateur sans rangée. */
private class Wide(val block: BlockPlace, val x: Dp, val y: Dp, val name: Float, val centered: Boolean, val side: Dp, val headTop: Dp, val headEnd: Dp, val shelf: Dp, val bottom: Dp)

private fun wide(form: Form, w: Dp, h: Dp, titles: Boolean, said: Boolean = false): Wide {
    // Une fenêtre plus large que la maquette : la composition reste au milieu.
    val e = ((w - 1280.dp) / 2).coerceAtLeast(0.dp)
    val ex = e.value.toDouble()
    val d = (h - 820.dp).coerceIn((-140).dp, 260.dp) / 2
    val g = when {
        form == Form.PhoneLand && titles -> Wide(BlockPlace(146.0, 132.0, 168.0), 272.dp, 52.dp, 34f, false, 54.dp, 14.dp, 50.dp, 242.dp, 16.dp)
        // Un petit téléphone couché : tout se serre, le bouton reste à l'écran.
        form == Form.PhoneLand && h < 390.dp -> Wide(BlockPlace(126.0, h.value * 0.42, 148.0), 230.dp, h * 0.18f, 28f, false, 40.dp, 10.dp, 40.dp, 0.dp, 8.dp)
        form == Form.PhoneLand -> Wide(BlockPlace(166.0, h.value * 0.44, 190.0), 300.dp, h * 0.2f, 34f, false, 54.dp, 14.dp, 50.dp, 0.dp, 14.dp)
        form == Form.TabletPortrait && titles -> Wide(BlockPlace(w.value / 2.0, 262.0, 330.0), 0.dp, 462.dp, 54f, true, 44.dp, 58.dp, 26.dp, 760.dp, 35.dp)
        form == Form.TabletPortrait -> Wide(BlockPlace(w.value / 2.0, h.value * 0.33, 420.0), 0.dp, h * 0.56f, 54f, true, 44.dp, 58.dp, 26.dp, 0.dp, 35.dp)
        titles -> Wide(BlockPlace(220.0 + ex, 236.0 + d.value / 2, 300.0), 424.dp + e, 92.dp + d / 2, 54f, false, 36.dp + e, 22.dp, 22.dp + e, 468.dp + d, 19.dp)
        else -> Wide(BlockPlace(300.0 + ex, h.value * 0.45, 420.0), 548.dp + e, h * 0.22f, 58f, false, 36.dp + e, 22.dp, 22.dp + e, 0.dp, 19.dp)
    }
    // Un bandeau : le texte remonte, et debout les titres descendent.
    return if (!said || !titles || form == Form.PhoneLand) g else Wide(g.block, g.x, g.y - if (form == Form.TabletPortrait) 22.dp else 14.dp, g.name, g.centered, g.side, g.headTop, g.headEnd, if (form == Form.TabletPortrait) 790.dp else g.shelf, g.bottom)
}

/** L'accueil d'une tablette, d'une fenêtre DeX et d'un téléphone couché : le bloc à côté, ou au-dessus sur une tablette debout. */
@Composable
fun WideHome(items: List<StageItem>, at: Int, a: StageActions, form: Form, bars: Bars, block: HomeBlock?, modifier: Modifier = Modifier, solo: Boolean = false, account: String = "", more: () -> Unit = a.add, start: Dp = 0.dp, end: Dp = 0.dp, banner: (@Composable () -> Unit)? = null) {
    val item = items[at]
    val t = texts()
    val p = LocalCristal.current
    val land = form == Form.PhoneLand
    val reduced = LocalReduced.current
    val titles = item.shelf != null
    BoxWithConstraints(modifier.fillMaxSize()) {
        val g = remember(form, maxWidth, maxHeight, titles, banner != null) { wide(form, maxWidth, maxHeight, titles, banner != null) }
        LaunchedEffect(g) { block?.lay(g.block) }
        // Le doigt sur le bloc : d'un ordinateur à l'autre, comme au téléphone.
        val move by rememberUpdatedState { d: Int -> if (!solo && at + d in items.indices) { a.go(at + d); block?.settle(d, reduced) } else block?.settle() }
        val side = (g.block.side * 1.25).dp
        Box(Modifier.offset(g.block.x.dp - side / 2, g.block.y.dp - side / 2).size(side).pointerInput(Unit) {
            var d = 0f
            detectHorizontalDragGestures({ d = 0f }, { val x = d / density; if (abs(x) > 64) move(if (x < 0) 1 else -1) else block?.settle() }, { block?.settle() }) { c, by -> c.consume(); d += by; block?.drag(d / density * 0.6f) }
        })
        Column(
            Modifier.then(if (g.centered) Modifier.fillMaxWidth().padding(horizontal = 40.dp) else Modifier.padding(start = maxOf(g.x, start + g.x - 40.dp), end = 24.dp + end))
                // Fenêtre basse : le texte remonte jusqu'aux commandes du haut, puis défile ; jamais sous la rangée du bas.
                .layout { m, c ->
                    val limit = (if (titles) g.shelf else maxHeight - maxOf(g.bottom, bars.bottom + 6.dp) - 76.dp).roundToPx()
                    val top = minOf(g.y, maxOf(g.headTop, bars.top) + 46.dp).roundToPx()
                    val q = m.measure(c.copy(minHeight = 0, maxHeight = (limit - top).coerceAtLeast(60.dp.roundToPx())))
                    val y = minOf(g.y.roundToPx(), limit - q.height).coerceAtLeast(top)
                    layout(q.width, y + q.height) { q.place(0, y) }
                }.verticalScroll(rememberScrollState()),
            horizontalAlignment = if (g.centered) Alignment.CenterHorizontally else Alignment.Start,
        ) {
            StateLine(item, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, gap = 10.dp, second = 4.dp)
            KText(item.name, KnStyle.title(g.name, 1f, -0.03f), Modifier.padding(top = if (land) 5.dp else 10.dp).offset(x = if (g.centered) 0.dp else (-g.name * 0.03f).dp), wrap = Wrap.Balance, maxLines = 3, align = if (g.centered) 0 else -1, title = true)
            if (!land || item.wake != null || item.telling) WideNote(item, g.centered)
            FlowRow(Modifier.padding(top = if (land) 14.dp else if (banner == null) 22.dp else if (g.centered) 14.dp else 16.dp), Arrangement.spacedBy(10.dp), Arrangement.spacedBy(8.dp)) {
                item.primary?.let { b ->
                    if (land) KButton(b.title, b.go, Modifier.command("connecter"), if (b.plain) Kind.Outline else Kind.Primary, icon = b.icon, enabled = b.enabled, text = 16f, padding = 20.dp, height = 46.dp)
                    else KButton(b.title, b.go, Modifier.command("connecter"), if (b.plain) Kind.Outline else Kind.Primary, Scale.Large, b.icon, enabled = b.enabled)
                }
                item.also?.let { b ->
                    if (land) KButton(b.title, b.go, Modifier.command("main"), enabled = b.enabled, text = 16f, padding = 20.dp, height = 46.dp)
                    else KButton(b.title, b.go, Modifier.command("main"), scale = Scale.Large, enabled = b.enabled)
                }
                item.second?.let { b ->
                    if (land) KButton(b.title, b.go, Modifier.command("ordinateur"), onLong = a.more.takeIf { item.more.isNotEmpty() }, icon = b.icon, enabled = b.enabled, text = 16f, padding = 20.dp, height = 46.dp)
                    else KButton(b.title, b.go, Modifier.command("ordinateur"), onLong = a.more.takeIf { item.more.isNotEmpty() }, scale = Scale.Large, icon = b.icon, enabled = b.enabled)
                }
            }
            if (item.profile != null && item.wake == null && (!land || !titles && item.also == null)) ChoiceRow(
                t.link("home.profileLabel"), profiles(item.profile), item.profile, a.profile,
                Modifier.padding(top = if (land || banner != null && g.centered) 12.dp else if (banner != null) 14.dp else 18.dp).widthIn(max = if (item.profile == CUSTOM) 520.dp else 420.dp),
            )
            if (banner != null) Box(Modifier.padding(top = if (land) 8.dp else 16.dp).widthIn(max = if (land) 510.dp else 700.dp)) { banner() }
        }
        Row(Modifier.align(Alignment.TopEnd).padding(top = maxOf(g.headTop, bars.top + 4.dp), end = maxOf(g.headEnd, end + 8.dp)), Arrangement.spacedBy(2.dp)) {
            val s = if (land) Scale.Small else Scale.Regular
            KButton(t.link("home.settings"), a.settings, Modifier.command("reglages"), Kind.Bare, s, Icons.reglages, padding = if (land) 10.dp else 12.dp)
            KButton(account.ifEmpty { signInLabel() }, a.account, Modifier.command("compte"), Kind.Bare, s, Icons.accounts, padding = if (land) 10.dp else 12.dp)
        }
        if (titles) WideShelf(item, a.shelf, g, form, Modifier.offset(y = g.shelf))
        if (!land || !titles) Others(items, at, a, more, solo, g.centered, Modifier.align(Alignment.BottomStart).padding(start = maxOf(g.side, start + 8.dp), end = maxOf(g.headEnd, end + 8.dp), bottom = maxOf(g.bottom, bars.bottom + 6.dp)))
    }
}

@Composable
private fun WideNote(item: StageItem, centered: Boolean) {
    val t = texts()
    val p = LocalCristal.current
    val align = if (centered) 0 else -1
    val live = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
    when (val w = item.wake) {
        null -> if (item.note.isNotEmpty()) KText(item.note, KnStyle.body(16f), Modifier.padding(top = 12.dp).widthIn(max = 520.dp), p.muted, align = align)
        is WakeNote.Asked -> Column(live.padding(top = 12.dp), horizontalAlignment = if (centered) Alignment.CenterHorizontally else Alignment.Start) {
            KText("*" + (w.by?.let { t.link("titles.wake.par", "p" to it) } ?: t.link("titles.wake.moi")) + "*", KnStyle.body(16f), align = align)
            KText(w.opens ?: t.link("titles.wake.attente"), KnStyle.body(16f), color = p.muted, align = align)
        }
        is WakeNote.Silent -> Column(live.padding(top = 12.dp).widthIn(max = 560.dp)) {
            KText(if (w.by == null && w.text.isNotEmpty()) w.text else t.link("titles.wake.rienT", "p" to w.by.orEmpty(), "n" to item.name), KnStyle.body(16f))
            Column(Modifier.padding(top = 10.dp), Arrangement.spacedBy(5.dp)) {
                for (i in 0..if (w.by == null) 1 else 2) Row {
                    Spacer(Modifier.padding(start = 1.dp, top = 6.7.dp, end = 8.dp).size(11.dp).ground(Color.Transparent, CutShape(2.dp), p.muted, 1.dp))
                    KText(t.link("titles.wake.verif.$i", "p" to w.by.orEmpty()), KnStyle.body(16f), color = p.textSecond)
                }
            }
        }
    }
}

/** Les autres ordinateurs, en bas : leur dernière image, leur bloc ; puis « Ajouter ou rejoindre ». */
@Composable
private fun Others(items: List<StageItem>, at: Int, a: StageActions, more: () -> Unit, solo: Boolean, tight: Boolean, modifier: Modifier) {
    val p = LocalCristal.current
    val t = texts()
    Row(modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Row(Modifier.weight(1f, fill = false).horizontalScroll(rememberScrollState()).semantics { contentDescription = t.link("home.others") }, Arrangement.spacedBy(6.dp)) {
            items.forEachIndexed { i, x ->
                if (i != at || solo) Pressable({ a.go(i) }, focus = FocusLook(14.dp, (-2).dp)) { s ->
                    Row(Modifier.ground(if (s.hover || s.pressed) p.surface.copy(alpha = 0.7f) else Color.Transparent, CutShape(14.dp)).padding(start = 8.dp, top = 8.dp, bottom = 8.dp, end = if (tight) 8.dp else 18.dp), Arrangement.spacedBy(if (tight) 16.dp else 20.dp), Alignment.CenterVertically) {
                        Box(Modifier.size(96.dp, 54.dp)) {
                            Vignette(remember(x.picture, x.thumb) { (x.thumb ?: x.picture)?.asImageBitmap() }, x.alive, 10.dp)
                            if (x.console) MiniStele(40.dp, Modifier.align(Alignment.BottomEnd).offset(6.dp, 9.dp), x.alive) else MiniBlock(34.dp, Modifier.align(Alignment.BottomEnd).offset(9.dp, 9.dp), x.tint, x.alive)
                        }
                        Column {
                            KText(x.name, KnStyle.body(16f, 620), maxLines = 1)
                            Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) { StateDot(x.dot, 14.5f); KText(if (x.tag.isEmpty()) x.state else x.state + " · " + x.tag, KnStyle.body(14.5f), color = p.muted, maxLines = 1) }
                        }
                    }
                }
            }
        }
        KButton(t.link("titles.plus"), more, Modifier.padding(start = 12.dp).command("plus"), Kind.Bare, icon = Icons.plus)
    }
}

/** La rangée des titres : le dernier en grand, les autres à côté. */
@Composable
private fun WideShelf(item: StageItem, a: ShelfActions, g: Wide, form: Form, modifier: Modifier) = SteadyShelf(item.id to item.shelf.order(), a) { held -> WideRow(item, held, g, form, modifier) }

@Composable
private fun WideRow(item: StageItem, a: ShelfActions, g: Wide, form: Form, modifier: Modifier) {
    val shelf = item.shelf ?: return
    val t = texts()
    val p = LocalCristal.current
    val land = form == Form.PhoneLand
    val titles = shelf as? Shelf.Titles
    val list = titles?.list.orEmpty()
    val opens = titles?.opens != false
    val first = titles?.first ?: 0
    val all = !item.friend && list.isNotEmpty() && titles?.lent != true
    Column(modifier.fillMaxWidth()) {
        if (!land) Row(Modifier.fillMaxWidth().padding(start = g.side, end = if (g.centered) 20.dp else g.side - 12.dp).height(44.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            KText(t.link(if (list.isNotEmpty() && list.all { it.app }) "titles.apps" else if (shelf == Shelf.Empty) "titles.vide.0" else "titles.mixte"), KnStyle(false, 620, 100f, 17f, 1.06f, -0.005f), title = true)
            if (all) KButton(t.link("titles.tout"), a.all, Modifier.command("tout"), Kind.Bare, Scale.Small, padding = 14.dp)
        }
        if (shelf == Shelf.Empty) return@Column KText(t.link("titles.vide.1", "n" to item.name), KnStyle.body(16f), Modifier.padding(start = g.side, end = g.side).widthIn(max = 560.dp), p.muted)
        val off = !item.alive || titles?.lent == true
        val (wide, small, tall) = if (land) Triple(212.dp, 80.dp, 120.dp) else Triple(300.dp, 114.dp, 171.dp)
        BoxWithConstraints(Modifier.padding(top = if (land) 0.dp else 6.dp).fillMaxWidth()) {
            // Sept places qui se partagent la largeur ; plus étroit, la rangée défile.
            val shown = list.take(if (first == 0) 7 else 9)
            val free = maxWidth - g.side * 2 - (if (first == 0) wide else small) - small * (shown.size - 1)
            val gap = if (land) 35.6.dp else if (shown.size > 1 && free / (shown.size - 1) >= 12.dp) minOf(free / (shown.size - 1), 26.dp) else 18.dp
            // Les maquettes coupent la rangée au bord de sa colonne.
            val out = if (land) g.side else if (g.centered) g.side - 4.dp else 0.dp
            Row(Modifier.padding(start = out).horizontalScroll(rememberScrollState()).padding(start = g.side - out, end = g.side, bottom = 24.dp), Arrangement.spacedBy(gap)) {
                shown.forEachIndexed { i, x -> key(x.id) {
                    val say = (if (i == first && opens) t.link("titles.reprendre") + ", " else "") + x.name + if (x.favorite) ", " + t.link("titles.favori") else ""
                    Seen(opens, say, { a.open(x) }, if (item.friend || !opens) null else ({ a.favorite(x) }), FocusLook(11.dp, 4.dp), Modifier.width(if (i == first) wide else small)) {
                        if (i == first) Resume(x, item.picture, tall, !land, off, opens) else Column(horizontalAlignment = Alignment.CenterHorizontally) {
                            Cover(x, Modifier.fillMaxWidth(), 9.dp, off)
                            if (x.app && !land) KText(x.name, KnStyle(false, 600, 100f, 14.5f, 1.2f), Modifier.padding(top = 10.dp), maxLines = 1, align = 0, spoken = "")
                        }
                    }
                } }
                // Couché, la hauteur ne laisse pas de titre à la rangée : « Tout voir » la finit.
                if (land && all) KButton(t.link("titles.tout"), a.all, Modifier.align(Alignment.CenterVertically).command("tout"))
            }
        }
    }
}

/** « Reprendre » : l'image du dernier titre, sa jaquette, et quand. */
@Composable
private fun Resume(x: Title, picture: android.graphics.Bitmap?, height: Dp, cover: Boolean, off: Boolean, opens: Boolean) {
    val t = texts()
    val own = cover(x).first
    val image = remember(x.id, picture, own) { x.wide ?: picture?.asImageBitmap() ?: own }
    Box(Modifier.fillMaxWidth().height(height).shade(Color(0x5205070A), 22.dp, 8.dp, shape = CutShape(11.dp)).clip(RoundedCornerShape(11.dp)).ground(Color(0xFF10151C), CutShape(0.dp))) {
        if (image != null) Picture(image, filter = if (off) asleep else null)
        Box(Modifier.fillMaxSize().drawWithContent {
            drawRect(Brush.verticalGradient(0.34f to Color(0x0005070A), 1f to Color(0xDB05070A)))
            drawContent()
            val w = 1.dp.toPx()
            drawRoundRect(Color.White.copy(alpha = 0.16f), Offset(w / 2, w / 2), Size(size.width - w, size.height - w), CornerRadius(11.dp.toPx() - w / 2), Stroke(w))
        }) {
            if (cover) Cover(x, Modifier.align(Alignment.BottomStart).padding(start = 14.dp, bottom = 14.dp).width(52.dp).ring(5.dp), 5.dp, off = off, shaded = false)
            Column(Modifier.align(Alignment.BottomStart).padding(start = if (cover) 80.dp else 14.dp, end = 14.dp, bottom = 13.dp)) {
                val s = KnStyle.body(14f, leading = 1.35f)
                if (opens) KText(t.link("titles.reprendre"), s, color = Color(0xFFDCE5E9), spoken = "")
                KText(x.name, KnStyle(false, 660, 112f, if (cover) 20f else 17f, 1.15f, -0.015f), color = Color.White, maxLines = 1, spoken = "")
                if (x.played.isNotEmpty()) KText(x.played, s, color = Color(0xFFDCE5E9), maxLines = 1, spoken = "")
            }
        }
    }
}
