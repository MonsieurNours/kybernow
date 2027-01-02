package fr.leslignesclaires.kybernow.ui.home

import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import fr.leslignesclaires.kybernow.ui.cristal.LocalWindows
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.FocusDirection
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.widthIn
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusRestorer
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Picture
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLegend
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.command
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.shade
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.max
import kotlin.math.min

/** Où est le focus de l'accueil de la télé : la vitrine le pose, l'app part de « Se connecter ». */
enum class TvFocus { Connect, Computer, Titles, Others, Top, Profile, Cancel, None }

/**
 * L'accueil d'une télé, à la télécommande ou à la manette. L'ordinateur choisi et son bloc ; ses titres ; plus bas, les
 * autres ordinateurs, que la page remonte quand le focus y descend. Celui d'un ami n'a ni favoris ni « Tout voir ».
 */
@Composable
fun TvHome(items: List<StageItem>, at: Int, a: StageActions, block: HomeBlock?, modifier: Modifier = Modifier, focus: TvFocus = TvFocus.Connect, focusAt: Int = 0, banner: (@Composable () -> Unit)? = null) {
    val item = items[at]
    val t = texts()
    val solo = items[at].friend
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val roomy = item.shelf == null
    val silent = item.wake is WakeNote.Silent
    var low by remember { mutableStateOf(focus == TvFocus.Others) }
    // La page suit le focus de la rangée du bas : elle remonte avec lui, et il revient au dernier bouton utilisé.
    val windows = LocalWindows.current
    var above by remember { mutableStateOf<FocusRequester?>(null) }
    // La commande de la rangée du bas que le focus vient de quitter : une fenêtre fermée l'y ramène, et ce n'est pas « d'où l'on est descendu ».
    var left by remember { mutableStateOf<FocusRequester?>(null) }
    var onTitle by remember { mutableStateOf("") }
    var onMain by remember { mutableStateOf(false) }
    val main = remember { FocusRequester() }
    val second = remember { FocusRequester() }
    val target = remember { FocusRequester() }
    val up = { if (runCatching { above?.requestFocus() }.getOrDefault(false) != true) runCatching { main.requestFocus() } }
    // Retour mène d'abord à « Se connecter » ; de là, il quitte l'app.
    val able = item.primary?.enabled != false
    var inside by remember { mutableStateOf(false) }
    var atStart by remember { mutableStateOf(false) }
    BackHandler(low || inside && !atStart) { if (low) up() else if (runCatching { main.requestFocus() }.getOrDefault(false) != true) runCatching { second.requestFocus() } }
    // « Jouer » d'une console éteinte est grisé : le focus va au bouton d'à côté, jamais nulle part.
    ArrivalFocus(if (focus == TvFocus.Connect) main else target, item.id, focus, focusAt, or = second.takeIf { focus == TvFocus.Connect })
    val shift by animateFloatAsState(if (low) -330f else 0f, if (still) snap() else tween(340, easing = KnTokens.Curves.out), label = "page")
    val base = if (roomy) BlockPlace(440.0, 470.0, 580.0) else BlockPlace(384.0, 326.0, 440.0)
    LaunchedEffect(low, onMain, roomy) {
        block?.lay(BlockPlace(base.x, base.y - (if (low) 330 else 0) - if (onMain) 4 else 0, base.side * if (onMain) 1.04 else 1.0))
        // Le bloc se tourne vers le bouton qui va l'ouvrir.
        block?.view?.lean(if (onMain) -13 / 9.0 else 0.0, if (onMain) -2 / 9.0 else 0.0)
    }
    block?.nameTop = if (roomy) 300f else 190f
    block?.nameStart = if (roomy) 830f else 706f
    fun mark(want: TvFocus, i: Int = 0) = if (focus == want && focusAt == i) Modifier.focusRequester(target) else Modifier

    Box(modifier.fillMaxSize().onFocusChanged { inside = it.hasFocus }) {
        Box(Modifier.fillMaxSize().graphicsLayer { translationY = shift * density }) {
            Row(Modifier.align(Alignment.TopEnd).padding(top = 46.dp, end = 86.dp).stopsAtEdges(), Arrangement.spacedBy(6.dp)) {
                TvButton(t.link("tv.home.add"), a.add, mark(TvFocus.Top, 0).command("ajout"), TvLook.Action, Icons.plus)
                TvButton(t.link("tv.home.join"), a.join, mark(TvFocus.Top, 1).command("joindre"), TvLook.Action, Icons.code)
                if (a.display != null || Available.everything) TvButton(t.link("titles.useAsDisplay.court"), a.display ?: {}, mark(TvFocus.Top, 2).command("ecran"), TvLook.Action, Icons.ecranplus, label = t.link("titles.useAsDisplay.menu"))
                TvButton(t.link("tv.home.settings"), a.settings, mark(TvFocus.Top, 3).command("reglages"), TvLook.Action, Icons.reglages)
            }
            Column(Modifier.offset(if (roomy) 830.dp else 706.dp, if (roomy) (if (silent) 220.dp else 300.dp) else if (silent) 112.dp else 136.dp).width(if (roomy) 994.dp else 1118.dp)
                // Au bord des boutons, on s'arrête : à gauche du premier, le focus tombait dans la rangée du bas.
                .stopsAtEdges()) {
                Row(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite }, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                    StateDot(item.dot, 32f)
                    KText(item.state, KnStyle.body(32f, 620))
                    if (item.system.isNotEmpty()) KText(item.system, KnStyle.body(32f), color = p.muted)
                }
                KText(item.name, KnStyle.title(84f, 1f, -0.032f), Modifier.padding(top = 14.dp).offset(x = (-2.5).dp), wrap = Wrap.Balance, maxLines = 2, title = true)
                TvWake(item)
                Row(Modifier.padding(top = if (silent) 20.dp else 34.dp).focusGroup(), Arrangement.spacedBy(18.dp), Alignment.CenterVertically) {
                    item.primary?.let { TvButton(it.title, it.go, Modifier.focusRequester(main).command("connecter"), if (it.plain) TvLook.Outline else TvLook.Primary, it.icon, enabled = it.enabled, onFocus = { f -> onMain = f && !it.plain; atStart = f }) }
                    item.also?.let { TvButton(it.title, it.go, Modifier.command("main"), enabled = it.enabled) }
                    item.second?.let { TvButton(it.title, it.go, mark(TvFocus.Computer).focusRequester(second).command("ordinateur"), icon = it.icon, enabled = it.enabled, onFocus = { f -> if (!able) atStart = f }) }
                }
                if (item.wake == null && item.profile != null) Row(Modifier.padding(top = 20.dp).offset(x = (-4).dp).focusGroup().semantics { contentDescription = t.link("home.profileLabel") }, Arrangement.spacedBy(4.dp)) {
                    profiles(item.profile).forEach { (i, name) -> TvButton(name, { a.profile(i) }, mark(TvFocus.Profile, i), TvLook.Choice, active = i == item.profile) }
                }
                // Une phrase longue tient sur sa ligne : le bandeau va jusqu'au bord de la page, plus loin que le reste de la colonne.
                if (banner != null) Box(Modifier.padding(top = 14.dp).wrapContentWidth(Alignment.Start, unbounded = true).widthIn(max = if (roomy) 980.dp else 1140.dp)) { banner() }
            }
            TvShelf(item, a.shelf, onTitle, { onTitle = it }, Modifier.offset(y = if (banner != null) 614.dp else 586.dp), if (focus == TvFocus.Titles) focusAt to target else null, solo)
            if (items.size > 1) Column(Modifier.offset(110.dp, 984.dp).semantics { contentDescription = t.link("tv.home.others") }) {
                KText(t.link("tv.home.others"), KnStyle(false, 600, 100f, 28f, 1.06f), color = p.textSecond, title = true)
                var slide by remember { mutableFloatStateOf(0f) }
                val slid by animateFloatAsState(slide, if (still) snap() else tween(320, easing = KnTokens.Curves.out), label = "ordinateurs")
                Row(
                    Modifier.padding(top = 14.dp).offset(x = (-16).dp).wrapContentWidth(Alignment.Start, unbounded = true).graphicsLayer { translationX = -slid * density }
                        .onFocusChanged { low = it.hasFocus }
                        .focusProperties {
                            onEnter = { if (windows?.last !== left) above = windows?.last }
                            // Au bout de la rangée, on s'arrête : à droite du dernier, le focus partait en haut de la page.
                            onExit = {
                                left = windows?.last
                                when (requestedFocusDirection) {
                                    FocusDirection.Up -> up()
                                    FocusDirection.Left, FocusDirection.Right, FocusDirection.Down -> cancelFocusChange()
                                    else -> {}
                                }
                            }
                        }.focusGroup(),
                    Arrangement.spacedBy(18.dp),
                ) {
                    var n = 0
                    // Une rangée plus longue que l'écran avance avec le focus : 260 points par ordinateur, 18 entre deux.
                    items.forEachIndexed { i, x -> key(x.id) { if (i != at) { val rank = n++; TvComputer(x, { a.go(i) }, mark(TvFocus.Others, rank)) { f -> if (f) slide = max(0f, rank * 278f + 260 - 1700) } } } }
                }
            }
        }
        // Le focus remonte : la page aussi.
        Box(Modifier.align(Alignment.BottomEnd).padding(end = 86.dp, bottom = 30.dp)) { TvLegend(hold = if (onTitle.isNotEmpty() && !solo && (item.shelf as? Shelf.Titles)?.opens == true) t.link("titles.maintenir") else null) }
    }
}

/** Une rangée de boutons : au bout, à gauche comme à droite, le focus ne bouge pas. */
private fun Modifier.stopsAtEdges() =
    focusProperties { onExit = { if (requestedFocusDirection == FocusDirection.Left || requestedFocusDirection == FocusDirection.Right) cancelFocusChange() } }.focusGroup()

@Composable
private fun TvWake(item: StageItem) {
    val t = texts()
    val p = LocalCristal.current
    when (val w = item.wake) {
        null -> if (item.telling) KText(item.note, KnStyle.body(28f), Modifier.padding(top = 20.dp).semantics { liveRegion = LiveRegionMode.Polite }, p.muted)
        is WakeNote.Asked -> Column(Modifier.padding(top = 20.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
            KText("*" + (w.by?.let { t.link("titles.wake.par", "p" to it) } ?: t.link("titles.wake.moi")) + "*", KnStyle.body(28f))
            KText(w.opens ?: t.link("titles.wake.attente"), KnStyle.body(28f), color = p.muted)
        }
        is WakeNote.Silent -> Column(Modifier.padding(top = 12.dp).semantics { liveRegion = LiveRegionMode.Polite }) {
            KText(if (w.by == null && w.text.isNotEmpty()) w.text else t.link("titles.wake.rienT", "p" to w.by.orEmpty(), "n" to item.name), KnStyle.body(27f))
            Column(Modifier.padding(top = 6.dp), Arrangement.spacedBy(3.dp)) {
                for (i in 0..if (w.by == null) 1 else 2) Row {
                    Spacer(Modifier.padding(start = 1.dp, top = 11.3.dp, end = 13.dp).size(18.dp).ground(Color.Transparent, CutShape(2.dp), p.muted, 2.dp))
                    KText(t.link("titles.wake.verif.$i", "p" to w.by.orEmpty()), KnStyle.body(27f), color = p.textSecond)
                }
            }
        }
    }
}

/** Un autre ordinateur : sa dernière image, son bloc dans le coin. */
@Composable
private fun TvComputer(x: StageItem, go: () -> Unit, modifier: Modifier, onFocus: (Boolean) -> Unit) {
    val p = LocalCristal.current
    TvPressable(go, modifier, onFocus = onFocus) { f ->
        Column(Modifier.width(260.dp).ground(Color.Transparent, CutShape(20.dp), if (f) p.text else Color.Unspecified, 3.dp).padding(16.dp, 20.dp, 16.dp, 18.dp)) {
            Box(Modifier.size(228.dp, 128.dp)) {
                Vignette(remember(x.picture, x.thumb) { (x.thumb ?: x.picture)?.asImageBitmap() }, x.alive, 14.dp)
                if (!x.console) MiniBlock(58.dp, Modifier.align(Alignment.BottomEnd).offset(10.dp, 14.dp), x.tint, x.alive)
            }
            KText(x.name, KnStyle(false, 600, 100f, 24f, 1.15f, -0.015f), Modifier.padding(top = 22.dp), maxLines = 1)
            Row(Modifier.padding(top = 3.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { StateDot(x.dot, 23f); KText(x.state, KnStyle.body(23f, 450), color = p.muted, maxLines = 1) }
        }
    }
}

/** La dernière image d'un ordinateur, en petit ; assombrie quand il dort. */
@Composable
fun Vignette(image: ImageBitmap?, alive: Boolean, radius: androidx.compose.ui.unit.Dp, modifier: Modifier = Modifier) {
    val line = Color(0x1AE3EDF0)
    Box(modifier.fillMaxSize().shade(Color(0x4705070A), 18.dp, 6.dp, shape = CutShape(radius)).drawWithContent {
        drawContent()
        val w = 1.dp.toPx()
        drawRoundRect(line, Offset(-w / 2, -w / 2), Size(size.width + w, size.height + w), CornerRadius(radius.toPx() + w / 2), Stroke(w))
    }.clip(RoundedCornerShape(radius)).ground(Color(0xFF05070A), CutShape(0.dp))) {
        if (image != null) Picture(image, filter = if (alive) null else dim)
    }
}

private val dim = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.15f); timesAssign(ColorMatrix().apply { setToScale(0.5f, 0.5f, 0.5f, 1f) }) })

/** La rangée des titres : le dernier en grand, les autres, puis « Tout voir ». Elle avance pour que le focus reste entier. */
@Composable
private fun TvShelf(item: StageItem, a: ShelfActions, on: String, onChange: (String) -> Unit, modifier: Modifier, focus: Pair<Int, FocusRequester>?, solo: Boolean) =
    SteadyShelf(item.id to item.shelf.order(), a) { held -> TvRow(item, held, on, onChange, modifier, focus, solo) }

/** [on] : le titre qui a le focus ; par son nom, pas par sa place, qui change. */
@Composable
private fun TvRow(item: StageItem, a: ShelfActions, on: String, onChange: (String) -> Unit, modifier: Modifier, focus: Pair<Int, FocusRequester>?, solo: Boolean) {
    val shelf = item.shelf ?: return
    val t = texts()
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val head = KnStyle(false, 620, 112f, 32f, 1.06f, -0.018f)
    if (shelf == Shelf.Empty) return Column(modifier.padding(start = 110.dp)) {
        Box(Modifier.height(44.dp)) { KText(t.link("titles.vide.0"), head, title = true) }
        KText(t.link("titles.vide.1", "n" to item.name), KnStyle.body(28f), Modifier.padding(top = 14.dp, bottom = 26.dp), p.muted)
        TvButton(t.link("titles.vide.2"), a.choose)
    }
    val titles = shelf as? Shelf.Titles
    val list = titles?.list.orEmpty()
    val opens = titles?.opens != false
    val star = { x: Title -> if (opens && !solo) a.favorite(x) }
    val off = !item.alive || titles?.lent == true
    Column(modifier.fillMaxWidth()) {
        Row(Modifier.height(44.dp).padding(start = 110.dp), Arrangement.spacedBy(26.dp)) {
            KText(t.link(if (list.isNotEmpty() && list.all { it.app }) "titles.apps" else "titles.mixte"), head, Modifier.alignByBaseline(), title = true)
            val focused = list.firstOrNull { it.id == on }
            val note = when {
                shelf == Shelf.Reading -> t.link("titles.lecture", "n" to item.name)
                off && opens && item.wake !is WakeNote.Silent -> (item.wake as? WakeNote.Asked)?.opens ?: t.link("titles.eteint")
                item.alive && focused != null -> listOf(focused.name, focused.sourceName, focused.played).filter { it.isNotEmpty() }.joinToString(" · ")
                // Déjà dit sous le nom de l'ordinateur : pas deux fois.
                titles != null && !(item.telling && item.note == titles.why) -> titles.why
                else -> ""
            }
            if (note.isNotEmpty()) KText(note, KnStyle.body(27f, 450, 1.06f), Modifier.alignByBaseline(), p.muted, maxLines = 1)
        }
        if (shelf == Shelf.Reading) return@Column Row(Modifier.padding(start = 110.dp, top = 20.dp).wrapContentWidth(Alignment.Start, unbounded = true), Arrangement.spacedBy(26.dp)) {
            for (i in 0..7) Spacer(Modifier.size(if (i == 0) 512.dp else 192.dp, 288.dp).graphicsLayer { alpha = 0.6f }.ground(p.wash(0.09f), CutShape(14.dp), p.line))
        }
        var x by remember(item.id) { mutableFloatStateOf(0f) }
        var whole by remember { mutableFloatStateOf(0f) }
        val slide by animateFloatAsState(x, if (still) snap() else tween(320, easing = KnTokens.Curves.out), label = "titres")
        // Un élément pris par le focus reste entier, avec un peu de ce qui suit.
        fun bring(i: Int, at: Float, width: Float) {
            val left = at + 110 // Sa place dans la rangée, marge comprise.
            var n = x
            if (left - x < 40) n = max(0f, left - 120) else if (left + width - x > 1920 - 110) n = left + width - 1920 + 230
            n = min(n, max(0f, whole - 1920 + 110))
            x = if (i == 0) 0f else n
        }
        Box(Modifier.padding(top = 20.dp).fillMaxWidth().height(300.dp)) {
            Row(
                Modifier.wrapContentWidth(Alignment.Start, unbounded = true).graphicsLayer { translationX = -slide * density }.onSizeChanged { whole = it.width.toFloat() }.padding(horizontal = 110.dp).focusGroup().focusRestorer(),
                Arrangement.spacedBy(26.dp),
            ) {
                val shown = list.take(9)
                shown.forEachIndexed { i, x0 -> key(x0.id) {
                    val at = remember { FloatArray(2) }
                    val own = remember { FocusRequester() }
                    val large = i == titles?.first
                    // Il a changé de place ou de taille : il garde le focus, et reste entier à l'écran.
                    LaunchedEffect(large) { if (on == x0.id) runCatching { own.requestFocus() } }
                    LaunchedEffect(i) { if (on == x0.id) { withFrameNanos { }; bring(i, at[0], at[1]) } }
                    val m = Modifier.onPlaced { at[0] = it.positionInParent().x; at[1] = it.size.width.toFloat() }.then(if (focus?.first == i) Modifier.focusRequester(focus.second) else Modifier).zIndex(if (on == x0.id) 1f else 0f).focusRequester(own)
                    val f = { yes: Boolean -> if (yes) { onChange(x0.id); bring(i, at[0], at[1]) } else if (on == x0.id) onChange("") }
                    if (large) TvResume(x0, item.picture?.takeIf { x0.app || x0.wide == null }, { if (opens) a.open(x0) }, { star(x0) }, off, m, f, opens) else TvCover(x0, { if (opens) a.open(x0) }, { star(x0) }, off, m, f, opens)
                } }
                if (!solo && titles?.lent != true) {
                    val at = remember { FloatArray(2) }
                    val i = shown.size
                    TvPressable(a.all, Modifier.onPlaced { at[0] = it.positionInParent().x; at[1] = it.size.width.toFloat() }.then(if (focus?.first == i) Modifier.focusRequester(focus.second) else Modifier).command("tout"), 1.075f, onFocus = { if (it) bring(i, at[0], at[1]) }) { f ->
                        Column(Modifier.size(192.dp, 288.dp).ground(if (f) p.text else p.background.copy(alpha = 0.52f), CutShape(14.dp), if (f) Color.Unspecified else p.lineStrong, 2.dp), Arrangement.spacedBy(14.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                            val ink = if (f) Color(0xFF05070A) else p.text
                            Picto(Icons.apps, 34.3.dp, color = ink)
                            KText(t.link("titles.tout"), KnStyle.body(26f, 600), color = ink)
                        }
                    }
                }
            }
        }
    }
}

/** Le contour du focus d'une jaquette : un vide d'encre, puis un anneau de givre. */
internal fun Modifier.tvHalo(on: Boolean, ring: Color, radius: androidx.compose.ui.unit.Dp) = if (!on) this else this
    .shade(Color(0x9905070A), 50.dp, 22.dp, shape = CutShape(radius))
    .ground(Color.Transparent, CutShape(0.dp))
    .drawWithContent {
        fun ring(e: Float, c: Color) = drawRoundRect(c, Offset(-e, -e), Size(size.width + 2 * e, size.height + 2 * e), CornerRadius(radius.toPx() + e))
        ring(10.dp.toPx(), ring)
        ring(5.dp.toPx(), Color(0xFF05070A))
        drawContent()
    }

@Composable
private fun TvCover(x: Title, go: () -> Unit, favorite: () -> Unit, off: Boolean, modifier: Modifier, onFocus: (Boolean) -> Unit, opens: Boolean = true) {
    val p = LocalCristal.current
    val t = texts()
    TvPressable(go, modifier.padding(top = if (x.app) 48.dp else 0.dp), 1.075f, x.name + if (x.favorite) ", " + t.link("titles.favori") else "", onLong = favorite, inert = !opens, onFocus = onFocus) { f ->
        Box(Modifier.width(192.dp).tvHalo(f, p.text, if (x.app) 42.dp else 14.dp)) {
            Cover(x, radius = 14.dp, off = off && !f, shaded = !f)
            if (x.favorite) Box(Modifier.align(Alignment.TopEnd).padding(10.dp).size(38.dp).ground(Color(0xA805070A), CutShape(9.dp)), Alignment.Center) { Picto(Icons.etoile, 26.4.dp, color = Color.White, filled = true) }
        }
    }
}

/** « Reprendre » : le dernier titre, en grand. */
@Composable
private fun TvResume(x: Title, picture: android.graphics.Bitmap?, go: () -> Unit, favorite: () -> Unit, off: Boolean, modifier: Modifier, onFocus: (Boolean) -> Unit, opens: Boolean = true) {
    val p = LocalCristal.current
    val t = texts()
    val own = cover(x).first
    val wide = remember(x.id, picture, own) { x.wide ?: picture?.asImageBitmap() ?: own }
    TvPressable(go, modifier, 1.05f, (if (opens) t.link("titles.reprendre") + ", " else "") + x.name, inert = !opens, onLong = favorite, onFocus = onFocus) { f ->
        Box(Modifier.size(512.dp, 288.dp).tvHalo(f, p.text, 14.dp).clip(RoundedCornerShape(14.dp)).ground(Color(0xFF10151C), CutShape(0.dp))) {
            if (wide != null) Picture(wide, filter = if (off && !f) dimTitle else null)
            Box(Modifier.fillMaxSize().drawBehind { drawRect(Brush.verticalGradient(0.34f to Color(0x0005070A), 1f to Color(0xDB05070A))) }) {
                Cover(x, Modifier.align(Alignment.BottomStart).padding(start = 24.dp, bottom = 24.dp).width(82.dp).ring(8.dp), 8.dp, off = off && !f, shaded = false)
                Column(Modifier.align(Alignment.BottomStart).padding(start = 128.dp, end = 20.dp, bottom = 22.dp)) {
                    val s = KnStyle.body(24f, 450, 1.35f)
                    if (opens) KText(t.link("titles.reprendre"), s, color = Color(0xFFDCE5E9))
                    KText(x.name, KnStyle(false, 660, 112f, 34f, 1.15f, -0.015f), color = Color.White, maxLines = 1)
                    if (x.played.isNotEmpty()) KText(x.played, s, color = Color(0xFFDCE5E9), maxLines = 1)
                }
            }
        }
    }
}

private val dimTitle = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(0.25f); timesAssign(ColorMatrix().apply { setToScale(0.62f, 0.62f, 0.62f, 1f) }) })
