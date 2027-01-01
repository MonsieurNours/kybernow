package fr.leslignesclaires.kybernow.ui.start

import android.os.SystemClock
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyBlock
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.LocalTyping
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.blockPlace
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.home.HomeBlock

/*
 * Les premiers pas (docs/refonte-0.90, `parcours`) : bienvenue, ajout, comptes, rejoindre. Une page à la fois, à côté du
 * bloc de l'accueil, qui garde sa place d'une page à l'autre et dit où l'on en est : éteint, le trait qui avance, allumé.
 */

/** Ce que montre le bloc : de 0, éteint, à 1, allumé ; la part du trait ; la dernière image de l'ordinateur ; de combien il s'entrouvre. */
data class Mood(val life: Double = 0.0, val beam: Double = 0.0, val picture: ImageBitmap? = null, val size: JourneyBlock? = JourneyBlock.Large, val open: Double = 0.0)

/** Ce que le système couvre en haut, imposé par la vitrine : le téléphone des maquettes. */
internal val LocalTopBar = staticCompositionLocalOf<Dp?> { null }

/** La forme de l'écran, et ce que le système y couvre. */
class Place(val form: Form, val width: Dp, val height: Dp, val top: Dp, val bottom: Dp, val start: Dp, val end: Dp)

/** Une page des premiers pas. [block] nul : un essai, ou une page sans bloc ([Mood.size] nul). */
@Composable
fun StartPage(block: HomeBlock?, mood: Mood, page: @Composable (Place) -> Unit) {
    val tv = LocalTv.current
    val reduced = LocalReduced.current
    if (block != null) {
        LaunchedEffect(mood) { block.mood(mood.life, mood.beam, mood.picture?.asAndroidBitmap(), mood.size == null, reduced, mood.open) }
        DisposableEffect(block) { onDispose { block.settled() } }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val form = Form.of(maxWidth, maxHeight, tv)
        val (w, h) = maxWidth to maxHeight
        val s = WindowInsets.safeDrawing.asPaddingValues()
        val top = LocalTopBar.current ?: s.calculateTopPadding()
        if (block != null && mood.size != null) LaunchedEffect(form, w, h, mood.size, top) { block.lay(form.blockPlace(mood.size, w.value.toDouble(), h.value.toDouble(), top)) }
        // On tape : là où la page est sous le bloc, il s'efface et lui rend sa place. Sinon le texte passerait par-dessus.
        val ime = WindowInsets.ime
        val density = LocalDensity.current
        val open by remember(ime, density) { derivedStateOf { ime.getBottom(density) > 0 } }
        val typing = open && (form == Form.Phone || form == Form.TabletPortrait)
        if (block != null) LaunchedEffect(block, typing) { block.typing(typing, reduced) }
        CompositionLocalProvider(LocalTyping provides typing, LocalWide provides (form == Form.Tablet || form == Form.TabletPortrait)) { Tinted(LocalCristal.current.copy(overPicture = mood.picture != null || LocalCristal.current.overPicture)) {
            page(Place(form, w, h, top, s.calculateBottomPadding(), s.calculateStartPadding(LayoutDirection.Ltr), s.calculateEndPadding(LayoutDirection.Ltr)))
        } }
    }
}

/** Une attente : le voyant, ce qu'on attend, et ce qu'il faut savoir. Un lecteur d'écran l'annonce. */
@Composable
fun Waits(text: String, modifier: Modifier = Modifier, note: String = "", dot: Dot = Dot.Waiting) {
    val p = LocalCristal.current
    val s = if (LocalTv.current) 28f else 16f
    Row(modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(if (LocalTv.current) 20.dp else 12.dp)) {
        Box(Modifier.height((s * 1.45f).dp), Alignment.Center) { StateDot(dot, s) }
        Column {
            KText(text, KnStyle.body(s, 600))
            if (note.isNotEmpty()) KText(note, KnStyle.body(if (LocalTv.current) 26f else 15f), color = p.muted)
        }
    }
}

/** Vrai à l'arrivée d'une liste et juste après un changement : les lignes n'obéissent pas, le temps que l'œil voie où elles sont. */
internal val LocalHold = compositionLocalOf<() -> Boolean> { { false } }

/**
 * Une liste qui change toute seule (ordinateurs du réseau). Pendant une demi-seconde à son arrivée, puis après [what], aucun appui n'est pris : un
 * ordinateur qui apparaît ne prend jamais la place de ce qu'on allait toucher.
 */
@Composable
fun Steady(what: Any, content: @Composable () -> Unit) {
    val at = remember { longArrayOf(SystemClock.uptimeMillis()) }
    val seen = remember { arrayOf(what) }
    if (seen[0] != what) { seen[0] = what; at[0] = SystemClock.uptimeMillis() }
    CompositionLocalProvider(LocalHold provides { SystemClock.uptimeMillis() - at[0] < 500 }, content = content)
}

/** Un petit titre dans une page. */
@Composable
fun Small(text: String, modifier: Modifier = Modifier) {
    val tv = LocalTv.current
    KText(text, KnStyle.body(if (tv) 28f else 16f, 600, 1.06f), modifier.padding(top = if (tv) 30.dp else 18.dp, bottom = if (tv) 14.dp else 8.dp), LocalCristal.current.textSecond, title = true)
}

/**
 * Une ligne qui mène ailleurs : son signe, son nom, ce qu'elle fait. [act] : un ordinateur trouvé, avec ce qu'on en fait à
 * droite ; [out] : elle ouvre le navigateur ; [waits] : un voyant devant l'explication.
 */
@Composable
fun Way(icon: String, title: String, detail: String, press: () -> Unit, modifier: Modifier = Modifier, act: String = "", out: Boolean = false, waits: Boolean = false, enabled: Boolean = true) {
    val hold = LocalHold.current
    val go = { if (!hold()) press() }
    val p = LocalCristal.current
    val tv = LocalTv.current
    val dark = Color(0xFF05070A)
    val body = @Composable { fill: Color, line: Color, on: Boolean ->
        val ink = if (on) dark else p.text
        val soft = if (on) Color(0xFF3E4B55) else p.muted
        Row(
            (if (LocalWide.current) Modifier.fillMaxSize() else Modifier.fillMaxWidth()).ground(fill, CutShape(if (tv) 18.dp else 12.dp), line, if (act.isNotEmpty() && !on) 1.5.dp else 1.dp).heightIn(min = if (tv) 102.dp else if (LocalWide.current) 68.dp else 60.dp)
                .padding(start = if (tv) 28.dp else 14.dp, end = if (tv) 32.dp else 14.dp, top = if (tv) 12.dp else 6.dp, bottom = if (tv) 12.dp else 6.dp),
            Arrangement.spacedBy(if (tv) 26.dp else 16.dp), Alignment.CenterVertically,
        ) {
            Picto(icon, if (tv) 42.dp else 25.1.dp, color = if (on) Color(0xFF5340E6) else p.accent)
            Column(Modifier.weight(1f)) {
                KText(title, KnStyle.body(if (tv) 30f else 16.5f, 620, 1.25f), color = ink)
                if (detail.isNotEmpty()) Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                    if (waits) StateDot(Dot.Waiting, if (tv) 25f else 14.5f)
                    KText(detail, KnStyle.body(if (tv) 25f else 14.5f, leading = 1.3f), color = soft)
                }
            }
            if (act.isNotEmpty()) KText(act, KnStyle.body(if (tv) 26f else 15f, 600), color = if (on) dark else p.accent, spoken = "")
            else if (enabled) Picto(if (out) Icons.biais else Icons.suite, if (tv) 29.dp else 17.2.dp, color = soft)
        }
    }
    val said = listOf(title, detail, act).filter { it.isNotEmpty() }.joinToString(", ")
    if (tv) TvPressable(go, modifier.fillMaxWidth(), label = said, enabled = enabled) { f -> body(if (f) p.text else p.surface.copy(alpha = 0.62f), if (f) Color.Transparent else p.line, f) }
    else Pressable(go, modifier.fillMaxWidth(), enabled, label = said, focus = FocusLook(12.dp), align = Alignment.CenterStart) { s ->
        body(if (s.hover || s.pressed) p.relief else p.surface.copy(alpha = 0.62f), if (act.isNotEmpty()) p.accent.copy(alpha = 0.7f) else p.line, false)
    }
}

/** Les lignes d'une page, à la distance de la maquette. */
@Composable
fun Ways(modifier: Modifier = Modifier, content: @Composable () -> Unit) = Column(modifier.fillMaxWidth(), Arrangement.spacedBy(if (LocalTv.current) 14.dp else 8.dp)) { content() }

/** Les façons de faire : deux par rangée sur une page large, à la même hauteur ; une par rangée ailleurs. */
@Composable
fun WayGrid(ways: List<@Composable (Modifier) -> Unit>) = Ways {
    if (!LocalWide.current) ways.forEach { it(Modifier) }
    else ways.chunked(2).forEach { two -> Row(Modifier.height(IntrinsicSize.Max), Arrangement.spacedBy(8.dp)) { two.forEach { w -> Box(Modifier.weight(1f)) { w(Modifier.fillMaxHeight()) } }; if (two.size == 1) Spacer(Modifier.weight(1f)) } }
}

/** Une page large : tablette, fenêtre de bureau. */
internal val LocalWide = staticCompositionLocalOf { false }

/**
 * Un code, un signe par case, par groupes de [group]. [size] : celle des signes. [at] : la case qui attend un chiffre ;
 * [bad] : le code est refusé ; [slots] : autant de cases, même vides.
 */
@Composable
fun Digits(code: String, group: Int, size: Float, modifier: Modifier = Modifier, slots: Int = code.length, at: Int = -1, bad: Boolean = false, typed: Boolean = false) = BoxWithConstraints(modifier) {
    // À l'étroit (téléphone couché), les cases rétrécissent ensemble : jamais un signe hors de l'écran.
    val gap = if (LocalTv.current) size * 0.141f else 5f
    val turns = if (slots > 0) (slots - 1) / group else 0
    val need = slots * size * 1.42f + (slots - 1 + turns) * gap + turns * size * 0.3f
    if (constraints.hasBoundedWidth && need > maxWidth.value) Cells(code, group, size * maxWidth.value / need, gap * maxWidth.value / need, slots, at, bad, typed) else Cells(code, group, size, gap, slots, at, bad, typed)
}

@Composable
private fun Cells(code: String, group: Int, size: Float, gap: Float, slots: Int, at: Int, bad: Boolean, typed: Boolean) {
    val p = LocalCristal.current
    val said = code.toList().joinToString(" ")
    Row(Modifier.semantics(mergeDescendants = true) { contentDescription = said }, Arrangement.spacedBy(gap.dp)) {
        repeat(slots) { i ->
            if (i > 0 && i % group == 0) Spacer(Modifier.width((size * 0.3f).dp))
            val here = i == at
            Box(
                Modifier.size((size * 1.42f).dp, (size * 1.86f).dp).ground(if (typed) p.band else p.relief, CutShape(6.dp), if (bad) p.bad else if (here) p.accent else p.lineStrong, if (here) 2.dp else if (bad) 1.5.dp else 1.dp).clearAndSetSemantics { },
                Alignment.Center,
            ) { code.getOrNull(i)?.let { KText(it.toString(), KnStyle.mono(size, 500, 1f, 0f), maxLines = 1, shaded = false) } }
        }
    }
}

/** Une empreinte, par groupes de quatre signes. [size] : celle des signes ; [marked] : celle d'Admin, à comparer. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun Groups(fingerprint: String, size: Float, modifier: Modifier = Modifier, marked: Boolean = false) {
    val p = LocalCristal.current
    FlowRow(modifier.semantics(mergeDescendants = true) { contentDescription = fingerprint }, Arrangement.spacedBy(if (marked) 3.dp else (size * 0.3f).dp), Arrangement.spacedBy(if (marked) 3.dp else (size * 0.3f).dp)) {
        fingerprint.split(' ').filter { it.isNotBlank() }.forEach { g ->
            Box(Modifier.ground(p.relief, CutShape(if (marked) 5.dp else 8.dp), if (marked) p.accent else p.lineStrong).padding(horizontal = (size * 0.5f).dp, vertical = (size * if (marked) 0.45f else 0.5f).dp).clearAndSetSemantics { }, Alignment.Center) {
                KText(g, KnStyle.mono(size, 500, 1f, -0.03f), maxLines = 1, shaded = false)
            }
        }
    }
}

/**
 * Où regarder dans Admin : une page en petit, quatre groupes à leur place. Jamais l'empreinte reçue : recopiée ici, elle serait
 * toujours la même des deux côtés, et la comparaison ne servirait à rien.
 */
@Composable
fun AdminGlimpse(modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val k = if (LocalTv.current) 1.72f else 1f
    Column(modifier.ground(p.band, CutShape((8 * k).dp), p.line).clearAndSetSemantics { }) {
        Spacer(Modifier.height((16 * k).dp).width((226 * k).dp).drawBehind { drawRect(p.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) })
        Row(Modifier.padding(start = (10 * k).dp, top = (10 * k).dp), Arrangement.spacedBy((7 * k).dp)) { repeat(3) { Spacer(Modifier.size((34 * k).dp, (5 * k).dp).ground(if (it == 1) p.accent else p.lineStrong, CutShape(3.dp))) } }
        Groups("•••• •••• •••• ••••", 13f * k, Modifier.padding((10 * k).dp), marked = true)
    }
}

/** Ce qu'apporte un compte : un signe, un titre, une phrase ; en deux colonnes sur une page large. */
@Composable
fun Gains(lines: List<Triple<String, String, String>>, modifier: Modifier = Modifier) {
    val tv = LocalTv.current
    if (!LocalWide.current) Column(modifier.fillMaxWidth(), Arrangement.spacedBy(if (tv) 26.dp else 15.dp)) { lines.forEach { Gain(it, Modifier) } }
    else Column(modifier.fillMaxWidth(), Arrangement.spacedBy(24.dp)) { lines.chunked(2).forEach { two -> Row(horizontalArrangement = Arrangement.spacedBy(34.dp)) { two.forEach { Gain(it, Modifier.weight(1f)) } } } }
}

@Composable
private fun Gain(line: Triple<String, String, String>, modifier: Modifier) {
    val (icon, title, text) = line
    val tv = LocalTv.current
    val wide = LocalWide.current
    Row(modifier.semantics(mergeDescendants = true) { }, Arrangement.spacedBy(if (tv) 31.dp else 15.dp)) {
        Picto(icon, if (tv) 44.5.dp else 26.4.dp, Modifier.padding(top = 1.dp), LocalCristal.current.accent)
        Column { KText(title, KnStyle.body(if (tv) 32f else if (wide) 17f else 16f, 620)); KText(text, KnStyle.body(if (tv) 27f else if (wide) 15.5f else 15f, leading = 1.4f), Modifier.padding(top = if (wide) 2.dp else 0.dp), wrap = Wrap.Plain) }
    }
}

/** Les trois traits d'avancement de la bienvenue. */
@Composable
fun Progress(at: Int, said: String, modifier: Modifier = Modifier, wide: Boolean = false) {
    val p = LocalCristal.current
    val tv = LocalTv.current
    Row(modifier.semantics { contentDescription = said }, Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
        repeat(3) { Spacer(Modifier.size(if (tv) 80.dp else if (wide) 44.dp else 30.dp, if (tv) 7.dp else 4.dp).ground(if (it <= at) p.text else p.text.copy(alpha = 0.3f), CutShape(if (tv) 4.dp else 2.dp))) }
    }
}
