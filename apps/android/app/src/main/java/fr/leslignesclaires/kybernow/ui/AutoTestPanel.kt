package fr.leslignesclaires.kybernow.ui

import fr.leslignesclaires.kybernow.ui.cristal.stopsTouch
import fr.leslignesclaires.kybernow.ui.cristal.mainButton
import fr.leslignesclaires.kybernow.ui.cristal.Window
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.block.CrystalBlockView
import fr.leslignesclaires.kybernow.model.AutoProfile
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.model.AutoSummary
import fr.leslignesclaires.kybernow.model.HostSettings
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Page
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.liveBlock
import fr.leslignesclaires.kybernow.ui.cristal.pageItem
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.settings.thisDevice
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.sqrt

/*
 * Profil Auto (docs/link-ui.md, « Profil Auto et débit adaptatif ») : le panneau du test, par-dessus l'écran du moment
 * (accueil, réglages), et ce que les autres écrans en montrent (« Choisi par le test du {date} ({réseau}). »).
 */

/** Ce que le panneau demande à l'app. */
class AutoTestActions(val apply: () -> Unit, val cancel: () -> Unit, val again: () -> Unit)

private enum class TestPage { STEPS, RESULT, ERROR }

/** Où se tient le panneau : tout l'écran d'un téléphone, le même couché, une fenêtre au milieu des grands écrans. */
private enum class TestForm { PHONE, LAND, WINDOW }

/**
 * Le panneau : le bloc de l'ordinateur, dont la coupe s'allume d'une part par étape faite, puis s'ouvre sur sa dernière
 * image ; à côté, les étapes et leurs mesures, puis « Réglages proposés », avec la raison de chacun. Rien ne change avant
 * « Appliquer ». Un échec dit pourquoi. Retour : « Annuler ». [live] : le bloc vivant (faux dans les essais sans le
 * moteur natif). [onBlock] : la vitrine des captures.
 */
@Composable
fun AutoTestPanel(state: AutoTestState, actions: AutoTestActions, tint: KnTokens.Tint = KnTokens.Tint.Spectre, picture: ImageBitmap? = null, live: Boolean = true, onBlock: ((CrystalBlockView) -> Unit)? = null) {
    BackHandler { actions.cancel() }
    val p = LocalCristal.current
    val tv = LocalTv.current
    val d = LocalDensity.current
    // Rien ne passe à l'écran de dessous, ni au doigt ni à la télécommande.
    Window(modifier = Modifier.fillMaxSize().stopsTouch().semantics { paneTitle = state.name }) { Box(contentAlignment = Alignment.Center) {
        // À la télé : la même fenêtre, lisible à trois mètres.
        CompositionLocalProvider(LocalDensity provides if (tv) Density(d.density * 1.75f, d.fontScale) else d) {
            BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
                val w = maxWidth
                val h = maxHeight
                val form = if (maxWidth >= 980.dp && maxHeight >= 590.dp) TestForm.WINDOW else if (maxHeight < 560.dp && maxWidth > maxHeight) TestForm.LAND else TestForm.PHONE
                val safe = WindowInsets.safeDrawing.asPaddingValues()
                val top = safe.calculateTopPadding()
                val bottom = safe.calculateBottomPadding()
                val start = safe.calculateStartPadding(LayoutDirection.Ltr)
                val end = safe.calculateEndPadding(LayoutDirection.Ltr)
                when (form) {
                    TestForm.WINDOW -> {
                        Spacer(Modifier.fillMaxSize().background(Color.Black.copy(alpha = if (p.dark) 0.66f else 0.42f)))
                        Box(Modifier.size(940.dp, 560.dp).ground(p.background, CutShape(18.dp, 28.dp), p.lineStrong).clip(CutShape(18.dp, 28.dp))) {
                            if (live) TestBlock(state, BlockPlace(190.0, 250.0, 236.0), Rect(22f, 22f, 368f, 538f), tint, picture, Modifier.fillMaxSize(), onBlock)
                            Box(Modifier.fillMaxSize().padding(start = 390.dp, end = 36.dp, top = 34.dp, bottom = 28.dp)) { TestPages(state, actions, form) }
                            // Le bloc passe derrière le texte ; le contour de la fenêtre reste entier par-dessus.
                            Spacer(Modifier.fillMaxSize().ground(Color.Transparent, CutShape(18.dp, 28.dp), p.lineStrong))
                        }
                    }
                    TestForm.LAND -> Box(Modifier.fillMaxSize().background(p.background)) {
                        val side = maxOf(w * 0.34f, 236.dp) + start
                        if (live) TestBlock(state, BlockPlace((start + (side - start) / 2).value.toDouble(), h.value / 2.0, 150.0), Rect(start.value + 12, 12f, side.value - 4, h.value - 12), tint, picture, Modifier.width(side).fillMaxHeight(), onBlock)
                        Box(Modifier.fillMaxSize().padding(start = side + 8.dp, end = maxOf(24.dp, end + 12.dp), top = maxOf(18.dp, top + 6.dp), bottom = maxOf(16.dp, bottom + 4.dp))) { TestPages(state, actions, form) }
                    }
                    TestForm.PHONE -> Box(Modifier.fillMaxSize().background(p.background), Alignment.TopCenter) {
                        // Un écran plus bas que la maquette rapproche le texte du bloc.
                        val less = (844.dp - h).coerceIn(0.dp, 70.dp)
                        if (live) TestBlock(state, BlockPlace(w.value / 2.0, 122.0 - less.value * 0.35 + (top - 47.dp).coerceAtLeast(0.dp).value, 118.0), Rect(12f, maxOf(top.value, 10f), w.value - 12, (244.dp - less + (top - 47.dp).coerceAtLeast(0.dp)).value - 6), tint, picture, Modifier.fillMaxWidth().height(244.dp - less + (top - 47.dp).coerceAtLeast(0.dp)), onBlock)
                        Box(Modifier.widthIn(max = 560.dp).fillMaxSize().padding(start = 20.dp, end = 20.dp, top = 250.dp - less + (top - 47.dp).coerceAtLeast(0.dp), bottom = maxOf(34.dp, bottom + 10.dp))) { TestPages(state, actions, form) }
                    }
                }
            }
        }
    }}
}

/**
 * Le bloc du test : une part de la coupe par étape faite, puis l'ouverture sur la dernière image. [place] : fermé ; [room] : ce
 * qu'il peut prendre, ouvert, sans toucher ni le bord ni le texte. Les deux dans les points du panneau, pas ceux de l'écran :
 * à la télé, ils diffèrent.
 */
@Composable
private fun TestBlock(state: AutoTestState, place: BlockPlace, room: Rect, tint: KnTokens.Tint, picture: ImageBitmap?, modifier: Modifier, onBlock: ((CrystalBlockView) -> Unit)?) = BoxWithConstraints(modifier) {
    val context = LocalContext.current
    val dark = LocalCristal.current.dark
    val reduced = LocalReduced.current
    val unit = (LocalDensity.current.density / context.resources.displayMetrics.density).toDouble()
    val view = remember { liveBlock(context, place.scaled(unit), dark, tint).also { it.setFixed(true); it.setBackdrop(false); onBlock?.invoke(it) } }
    DisposableEffect(view) { onDispose { view.release() } }
    val open = state.result != null && state.error == null && picture != null
    val to = openPlace(place, room)
    val share = openShare(to, maxWidth.value.toDouble(), maxHeight.value.toDouble())
    LaunchedEffect(place, room, open, unit) { view.setPlace((if (open) to else place).scaled(unit), if (open) 620.0 else 0.0) }
    LaunchedEffect(dark, reduced) { view.setDark(dark); view.setReduced(reduced) }
    LaunchedEffect(picture) { view.setPicture(picture?.asAndroidBitmap()) }
    // L'étape en cours compte : le trait avance avec elle, jamais avant.
    val done = state.steps.count { it.state != AutoStep.State.WAITING } / state.steps.size.coerceAtLeast(1).toFloat()
    LaunchedEffect(done, state.result != null, state.error != null, share) {
        when {
            state.error != null -> { view.setLife(0.42); view.beam(0.0, 320.0) }
            state.result != null -> { view.setLife(1.0); view.beam(1.0, 320.0); view.split(if (picture != null) share else 0.0, 620.0) }
            else -> { view.setLife(1.0); view.split(0.0, 320.0); view.beam(done.toDouble(), 620.0) }
        }
    }
    AndroidView({ view }, Modifier.fillMaxSize())
}

private fun BlockPlace.scaled(k: Double) = BlockPlace(x * k, y * k, side * k)

/** De combien ses moitiés s'écartent, ouvert, en côtés du bloc : il tient alors sur 1 + [GAP] côtés. */
internal const val GAP = 0.85

/** Le bloc ouvert : au milieu de sa place, aussi grand qu'elle le permet, un peu moins que fermé. */
internal fun openPlace(place: BlockPlace, room: Rect): BlockPlace =
    BlockPlace(room.center.x.toDouble(), room.center.y.toDouble(), minOf(place.side * 0.74, room.width / (1 + GAP), room.height / (1 + GAP)))

/** La part à demander au moteur (`split`) pour cet écart : la sienne se compte sur toute la vue, de [width] sur [height] (`images.es300.frag`, `wm`). */
internal fun openShare(p: BlockPlace, width: Double, height: Double): Double {
    val reach = maxOf(abs(p.x + p.y), abs(width - p.x + height - p.y), abs(width - p.x - p.y), abs(height - p.y - p.x)) / sqrt(2.0)
    return (p.side * GAP / sqrt(2.0) / reach).coerceIn(0.0, 1.0).pow(1 / 1.7)
}

@Composable
private fun TestPages(state: AutoTestState, actions: AutoTestActions, form: TestForm) {
    val page = if (state.error != null) TestPage.ERROR else if (state.result != null) TestPage.RESULT else TestPage.STEPS
    val t = texts()
    val phone = form == TestForm.PHONE
    val h2 = KnStyle(false, 640, 125f, if (phone) 27f else if (form == TestForm.LAND) 24f else 30f, 1.08f)
    Page(page, modifier = Modifier.fillMaxSize()) { at ->
        when (at) {
            TestPage.STEPS -> Framed(form, {
                KText(t.settings("test.titre"), h2, Modifier.pageItem(0), title = true)
                KText(t.settings("test.intro", "lemoi" to thisDevice(true)), KnStyle.body(16f), Modifier.pageItem(1).padding(top = 8.dp).widthIn(max = 460.dp), LocalCristal.current.muted, wrap = Wrap.Plain)
                val line = LocalCristal.current.line
                Column(Modifier.padding(top = 16.dp).semantics { liveRegion = LiveRegionMode.Polite }.drawBehind { drawLine(line, Offset.Zero, Offset(size.width, 0f), 1.dp.toPx()) }) {
                    state.steps.forEachIndexed { i, x -> StepRow(x, phone, Modifier.pageItem(2 + i)) }
                }
            }) { KButton(t.settings("test.annuler"), actions.cancel, Modifier.mainButton()) }
            TestPage.RESULT -> Framed(form, {
                KText(t.settings("test.propose"), h2, Modifier.pageItem(0), title = true)
                Column(Modifier.padding(top = 12.dp)) { state.choices.forEachIndexed { i, c -> ChoiceLine(c.title, c.value, c.reason, phone, Modifier.pageItem(1 + i)) } }
            }) {
                KButton(t.settings("test.appliquer"), actions.apply, Modifier.mainButton(), Kind.Primary, Scale.Large)
                KButton(t.settings("test.annuler"), actions.cancel, scale = Scale.Large)
                KButton(t.settings("test.refaire"), actions.again, kind = Kind.Bare)
            }
            TestPage.ERROR -> Framed(form, {
                KText(t.settings("test.titre"), h2, Modifier.pageItem(0), title = true)
                KText(state.error ?: "", KnStyle.body(17f), Modifier.pageItem(1).padding(top = 12.dp).semantics { liveRegion = LiveRegionMode.Polite })
            }) {
                KButton(stringResource(R.string.autotest_retry), actions.again, Modifier.mainButton(), Kind.Primary, Scale.Large)
                KButton(t.settings("test.annuler"), actions.cancel, scale = Scale.Large)
            }
        }
    }
}

/** Ce qui se lit, qui défile s'il le faut ; les boutons, toujours là, en bas. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Framed(form: TestForm, content: @Composable ColumnScope.() -> Unit, buttons: @Composable () -> Unit) {
    Column(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(rememberScrollState()), content = content)
        FlowRow(Modifier.pageItem(8).padding(top = if (form == TestForm.LAND) 10.dp else 14.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) { buttons() }
    }
}

/** Une étape : faite et sa mesure, en cours, passée et sa raison, ou à venir. */
@Composable
private fun StepRow(step: AutoStep, phone: Boolean, modifier: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    val waits = step.state == AutoStep.State.WAITING
    val done = step.state == AutoStep.State.DONE
    val text = step.text?.takeIf { !waits } ?: t.settings(if (step.state == AutoStep.State.RUNNING) "test.encours" else "test.attente")
    Row(
        modifier.fillMaxWidth().drawBehind { drawLine(p.line, Offset(0f, size.height), Offset(size.width, size.height), 1.dp.toPx()) }.heightIn(min = 50.dp).padding(vertical = 3.dp).semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(13.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(16.dp), Alignment.Center) { if (done) Picto(KnTokens.Icons.ok, 17.dp, color = p.ok) else HalfBox(step.state == AutoStep.State.RUNNING) }
        val title = @Composable { m: Modifier -> KText(step.title, KnStyle.body(if (phone) 15f else 15.5f, 560), m, if (waits) p.muted else p.text) }
        val measure = @Composable { m: Modifier -> KText(text, if (done) KnStyle.mono(if (phone) 12f else 13f, tracking = -0.075f) else KnStyle.body(14.5f), m, if (waits || step.state == AutoStep.State.SKIPPED) p.muted else p.text) }
        // Grands textes : la mesure passe dessous, chacune garde toute la ligne.
        if (androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.2f) Column(Modifier.weight(1f)) { title(Modifier); measure(Modifier) }
        else { title(Modifier.weight(1f)); measure(Modifier.widthIn(max = if (phone) 232.dp else 300.dp)) }
    }
}

/** Un réglage proposé : sa valeur, puis sa raison. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ChoiceLine(title: String, value: String, reason: String, phone: Boolean, modifier: Modifier) {
    val p = LocalCristal.current
    Row(
        modifier.fillMaxWidth().drawBehind { drawLine(p.line, Offset.Zero, Offset(size.width, 0f), 1.dp.toPx()) }.heightIn(min = if (phone) 58.dp else 54.dp).padding(vertical = 1.dp).semantics(mergeDescendants = true) {},
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        KText(title, KnStyle.body(15f), Modifier.width(if (phone) 112.dp else 172.dp), p.muted)
        val v = @Composable { KText(value, KnStyle.body(16f, 700, 1.25f)) }
        val r = @Composable { m: Modifier -> KText(reason, KnStyle.body(14.5f, leading = 1.25f), m, p.muted, wrap = Wrap.Plain) }
        if (phone) Column(Modifier.weight(1f)) { v(); r(Modifier) }
        else FlowRow(Modifier.weight(1f), Arrangement.spacedBy(12.dp)) { v(); r(Modifier.align(Alignment.CenterVertically)) }
    }
}

/** La case d'une étape : l'ordinateur d'un côté de la coupe quand elle est en cours, vide avant. */
@Composable
private fun HalfBox(running: Boolean) {
    val p = LocalCristal.current
    Spacer(Modifier.size(16.dp).drawBehind {
        val w = 1.5.dp.toPx()
        val r = 4.dp.toPx()
        if (running) drawPath(Path().apply { moveTo(r, 0f); lineTo(size.width, 0f); lineTo(0f, size.height); lineTo(0f, r); quadraticTo(0f, 0f, r, 0f); close() }, p.accent)
        drawRoundRect(if (running) p.accent else p.lineStrong, Offset(w / 2, w / 2), Size(size.width - w, size.height - w), CornerRadius(r - w / 2), Stroke(w))
    })
}

/**
 * Sous le débit, profil Auto : « Choisi par le test du {date} ({réseau}). » ; le réseau est celui du test (« Wi-Fi »,
 * « Ethernet », le nom du Wi-Fi), « Par le relais », ou la liaison mesurée quand le nom manque. Nul sans test lisible.
 */
@Composable
fun autoChosenBy(set: HostSettings): String? {
    val r = AutoSummary.parse(set.autoResult) ?: return null
    val locale = LocalConfiguration.current.locales[0]
    val network = when {
        r.network == AutoProfile.RELAY || r.link == "relay" -> stringResource(R.string.autotest_link_relay)
        r.network != null -> r.network
        r.link == "cable" -> stringResource(R.string.autotest_link_cable)
        else -> stringResource(R.string.autotest_link_wifi)
    }
    return stringResource(R.string.autotest_chosen_by, AutoProfile.date(r.at, locale), network)
}
