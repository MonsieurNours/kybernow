package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.ChoiceRow
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.IconButton
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.MiniStele
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.ShareRow
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.command
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.sideFor
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.abs
import kotlin.math.roundToInt

/** Ce que l'accueil demande. */
class StageActions(
    val go: (Int) -> Unit = {}, val profile: (Int) -> Unit = {}, val account: () -> Unit = {}, val settings: () -> Unit = {},
    val add: () -> Unit = {}, val join: () -> Unit = {}, val scan: () -> Unit = {}, /** Nul : aucun ordinateur ne sait s'en servir, la commande ne se montre pas. */ val display: (() -> Unit)? = null, val more: () -> Unit = {}, val shelf: ShelfActions = ShelfActions(),
)

/** Les barres du système, en points : l'accueil passe dessous, ses commandes non. */
data class Bars(val top: Dp, val bottom: Dp)

/**
 * L'accueil d'un téléphone debout. Les cotes sont celles de la maquette, à 390 × 844 : le haut et le bas se tiennent aux
 * bords, le bloc et son nom prennent ce qui reste. [solo] : l'ordinateur d'un ami, sans voisins.
 */
@Composable
fun PhoneHome(items: List<StageItem>, at: Int, a: StageActions, bars: Bars, block: HomeBlock?, modifier: Modifier = Modifier, solo: Boolean = false, banner: (@Composable () -> Unit)? = null) {
    val item = items[at]
    val t = texts()
    val shelf = item.shelf != null && (item.shelf != Shelf.Titles(emptyList())) && item.wake !is WakeNote.Silent
    val roomy = item.shelf == null
    Layout(
        modifier = modifier.fillMaxSize(),
        content = {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), Arrangement.SpaceBetween) {
                IconButton(Icons.accounts, t.link("home.accountMenu.manage"), a.account, Modifier.command("compte"), text = 17f, radius = 22.dp)
                IconButton(Icons.reglages, t.link("home.settings"), a.settings, Modifier.command("reglages"), text = 17f, radius = 22.dp)
            }
            Neighbours(items, at, a.go, block, solo, if (banner != null && !roomy) 3.dp else if (roomy) (-3).dp else (-0.8).dp)
            Points(if (solo) 0 else items.size, at)
            Body(if (banner != null) item.copy(note = "") else item, Modifier.verticalScroll(rememberScrollState()))
            Column { if (shelf) PhoneShelf(item, a.shelf) }
            Column(Modifier.padding(horizontal = 20.dp), Arrangement.spacedBy(10.dp)) {
                if (item.profile != null) ChoiceRow(t.link("home.profileLabel"), profiles(item.profile), item.profile, a.profile)
                ShareRow {
                    item.primary?.let { KButton(it.title, it.go, Modifier.command("connecter"), if (it.plain) Kind.Outline else Kind.Primary, Scale.Large, it.icon, enabled = it.enabled, text = if (it.plain) 16f else 17f, padding = 14.dp) }
                    item.second?.let { KButton(it.title, it.go, Modifier.command("ordinateur"), onLong = a.more.takeIf { item.more.isNotEmpty() }, scale = Scale.Large, icon = it.icon, enabled = it.enabled, text = 16f, padding = 14.dp) }
                }
                item.also?.let { KButton(it.title, it.go, Modifier.fillMaxWidth().command("main"), Kind.Outline, enabled = it.enabled, text = 16f) }
            }
            Bottom(a)
            Box { banner?.invoke() }
        },
    ) { m, c ->
        val u = density
        fun px(v: Float) = (v * u).roundToInt()
        val w = c.maxWidth
        val h = c.maxHeight
        val wide = Constraints(maxWidth = w)
        val full = Constraints.fixedWidth(w)
        val head = m[0].measure(full)
        val rise = bars.top.roundToPx() - px(47f)
        val foot = maxOf(px(24f), bars.bottom.roundToPx())
        val bar = m[6].measure(Constraints(minWidth = w - px(20f), maxWidth = w - px(20f)))
        val barY = h - foot - bar.height
        val acts = m[5].measure(full)
        val actsY = barY - px(11f) - acts.height
        val row = m[4].measure(full)
        val points = m[2].measure(wide)
        // Le nom et l'état : leur hauteur, au plus ce que laisse un bloc d'au moins 96 points.
        // Un bandeau sous le nom : le bloc lui laisse sa place.
        val said = banner != null
        val tight = said && !roomy
        val open = roomy && !said
        val note = m[7].measure(Constraints(minWidth = w - px(40f), maxWidth = w - px(40f)))
        val zone0 = px(if (open) 300f else if (tight) 180f else 232f)
        val least = px(96f)
        val zoneY = px(88f) + rise
        val gapPoints = px(if (open) 4f else if (tight) -16f else -2f)
        val gapBody = px(if (open) 25f else if (tight) 11f else 13f)
        val room = actsY - zoneY - row.height - if (said) note.height + px(8f) else 0
        val body = m[3].measure(Constraints(minWidth = w - px(40f), maxWidth = w - px(40f), maxHeight = maxOf(px(60f), room - least - gapPoints - points.height - gapBody)))
        // Une page plus haute que la maquette : la moitié de la place en plus va au bloc, l'autre respire au-dessus des boutons.
        val spare = h - px(844f) - rise - (foot - px(24f))
        val zone = (zone0 + if (spare > 0) spare / 2 else spare).coerceIn(least, maxOf(least, minOf(px(420f), room - gapPoints - points.height - gapBody - body.height)))
        val neighbours = m[1].measure(Constraints.fixed(w, zone))
        val pointsY = zoneY + zone + gapPoints
        val bodyY = pointsY + points.height + gapBody
        // La rangée des titres suit le nom, à la distance de la maquette ; jamais sous les boutons.
        val rowY = minOf(bodyY + if (said) maxOf(px(180f), px(90f) + note.height) else maxOf(px(108f), body.height - px(8f)), actsY - row.height)
        val noteY = minOf(bodyY + maxOf(px(102f), body.height + px(6f)), actsY - note.height - px(4f))
        val k = (zone.toFloat() / zone0).coerceAtMost(1.35f)
        block?.lay(BlockPlace(w / 2.0 / u, (zoneY + zone * (if (open) 0.48 else if (tight) 0.4612 else 0.4828)) / u, (if (open) 248.0 else if (tight) 132.0 else 196.0) * k))
        block?.nameTop = bodyY / u
        layout(w, h) {
            neighbours.place(0, zoneY)
            points.place((w - points.width) / 2, pointsY)
            body.place(px(20f), bodyY)
            row.place(0, rowY)
            note.place(px(20f), noteY)
            acts.place(0, actsY)
            bar.place(px(10f), barY)
            head.place(0, px(48f) + rise)
        }
    }
}

val PROFILES = listOf("game", "desktop", "max", "auto")

/** Les profils à montrer ; « Personnalisé » s'y ajoute quand les réglages s'écartent de celui qui est choisi. */
@Composable
fun profiles(chosen: Int?): List<Pair<Int, String>> {
    val t = texts()
    return (if (chosen == CUSTOM) PROFILES + "custom" else PROFILES).mapIndexed { i, k -> i to t.link("home.profiles.$k.name") }
}

/** La zone du bloc : le doigt y passe d'un ordinateur à l'autre, ses voisins dépassent des bords. */
@Composable
private fun Neighbours(items: List<StageItem>, at: Int, go: (Int) -> Unit, block: HomeBlock?, solo: Boolean, low: Dp) {
    val t = texts()
    val reduced = LocalReduced.current
    val move by rememberUpdatedState { d: Int ->
        val to = at + d
        if (!solo && to in items.indices) { go(to); block?.settle(d, reduced) } else block?.settle()
    }
    val alone by rememberUpdatedState(solo)
    val index by rememberUpdatedState(at)
    val count by rememberUpdatedState(items.size)
    Box(
        Modifier.clipToBounds().pointerInput(Unit) {
            var d = 0f
            detectHorizontalDragGestures(
                onDragStart = { d = 0f },
                onDragEnd = { val x = d / density; if (abs(x) > 64) move(if (x < 0) 1 else -1) else block?.settle() },
                onDragCancel = { block?.settle() },
            ) { change, by ->
                change.consume()
                d += by
                val edge = alone || (d > 0 && index == 0) || (d < 0 && index == count - 1)
                block?.drag(d / density * if (edge) 0.3f else 1f)
            }
        },
    ) {
        if (!solo) for (d in listOf(-1, 1)) items.getOrNull(at + d)?.let { n ->
            Pressable({ move(d) }, Modifier.align(if (d < 0) Alignment.CenterStart else Alignment.CenterEnd).offset((46 * d).dp, low), label = t.link(if (d < 0) "tel.prev" else "tel.next") + ", " + n.name, focus = FocusLook(14.dp)) {
                Box(Modifier.heightIn(min = 98.dp).alpha(0.62f), Alignment.TopCenter) { if (n.console) MiniStele(92.dp, lit = n.alive) else MiniBlock(92.dp, tint = n.tint, alive = n.alive) }
            }
        }
    }
}

@Composable
private fun Points(n: Int, at: Int) {
    val p = LocalCristal.current
    Row(Modifier.heightIn(min = 7.dp), Arrangement.spacedBy(8.dp)) {
        if (n > 1) for (i in 0 until n) Spacer(Modifier.size(if (i == at) 18.dp else 7.dp, 7.dp).ground(if (i == at) p.text else p.lineStrong, CutShape(2.dp)))
    }
}

/** Le nom, l'état, ce qu'il faut savoir. */
@Composable
private fun Body(item: StageItem, modifier: Modifier) {
    val p = LocalCristal.current
    val t = texts()
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        KText(item.name, KnStyle.title(30f, tracking = -0.028f), wrap = Wrap.Balance, align = 0, title = true)
        StateLine(item, Modifier.padding(top = 7.dp))
        val style = KnStyle.body(15f, leading = 1.35f)
        when (val w = item.wake) {
            null -> if (item.note.isNotEmpty()) KText(item.note, style, Modifier.padding(top = 3.dp), p.muted, Wrap.Balance, align = 0)
            is WakeNote.Asked -> Column(Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite }, horizontalAlignment = Alignment.CenterHorizontally) {
                val s = KnStyle.body(15f, leading = 1.4f)
                KText("*" + (w.by?.let { t.link("titles.wake.par", "p" to it) } ?: t.link("titles.wake.moi")) + "*", s, wrap = Wrap.Balance, align = 0)
                KText(w.opens ?: t.link("titles.wake.attente"), s, color = p.muted, wrap = Wrap.Balance, align = 0)
            }
            is WakeNote.Silent -> Column(Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite }, horizontalAlignment = Alignment.CenterHorizontally) {
                val s = KnStyle.body(15f, leading = 1.4f)
                KText(if (w.by == null && w.text.isNotEmpty()) w.text else t.link("titles.wake.rienT", "p" to w.by.orEmpty(), "n" to item.name), s, align = 0)
                Column(Modifier.padding(top = 14.dp).fillMaxWidth().ground(p.background.copy(alpha = 0.52f), CutShape(14.dp), p.line).padding(horizontal = 18.dp, vertical = 16.dp), Arrangement.spacedBy(9.dp)) {
                    for (i in 0..if (w.by == null) 1 else 2) Row {
                        Spacer(Modifier.padding(start = 1.dp, top = 6.3.dp, end = 8.dp).size(11.dp).ground(androidx.compose.ui.graphics.Color.Transparent, CutShape(2.dp), p.muted, 1.dp))
                        KText(t.link("titles.wake.verif.$i", "p" to w.by.orEmpty()), s, color = p.textSecond, wrap = Wrap.Plain)
                    }
                }
            }
        }
    }
}

/** « En ligne · Windows 11 Pro », sur une ligne de base. */
@Composable
fun StateLine(item: StageItem, modifier: Modifier = Modifier, text: Float = 16f, gap: Dp = 9.dp, second: Dp = 0.dp) {
    val p = LocalCristal.current
    androidx.compose.foundation.layout.FlowRow(modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(gap, Alignment.CenterHorizontally)) {
        Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
            StateDot(item.dot, text, Modifier.alignBy { it.measuredHeight })
            KText(item.state, KnStyle.body(text, 600), Modifier.alignByBaseline())
        }
        // L'ordinateur d'un ami : sa phrase prend la ligne.
        if (item.system.isNotEmpty() && !item.friend) KText(item.system, KnStyle.body(text), Modifier.padding(start = second), p.muted)
    }
}

/** Ajouter, Code, Scanner, Écran. */
@Composable
private fun Bottom(a: StageActions) {
    val p = LocalCristal.current
    val t = texts()
    val all = buildList {
        add(Entry("ajout", Icons.plus, t.link("tel.add"), t.link("phone.home.add"), a.add))
        add(Entry("joindre", Icons.code, t.link("tel.join"), t.link("phone.home.join"), a.join))
        add(Entry("scan", Icons.scan, t.link("tel.scan"), t.link("phone.home.scan"), a.scan))
        if (a.display != null || Available.everything) add(Entry("ecran", Icons.ecranplus, t.link("titles.useAsDisplay.court"), t.link("titles.useAsDisplay.menu"), a.display ?: {}))
    }
    Row(Modifier.drawBehind { val w = 1.dp.toPx(); drawLine(p.line, Offset(0f, w / 2), Offset(size.width, w / 2), w) }.padding(top = 5.dp)) {
        for (e in all) Pressable(e.go, Modifier.weight(1f).command(e.key), label = e.said, focus = FocusLook(gap = (-3).dp)) { s ->
            Column(Modifier.heightIn(min = 50.dp).ground(s.wash(p), CutShape(KnTokens.Radius.control)), Arrangement.spacedBy(3.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                Picto(e.icon, sideFor(16f), color = p.textSecond)
                KText(e.name, KnStyle.body(14f, 550), color = p.textSecond, maxLines = 1)
            }
        }
    }
}

private class Entry(val key: String, val icon: String, val name: String, val said: String, val go: () -> Unit)
