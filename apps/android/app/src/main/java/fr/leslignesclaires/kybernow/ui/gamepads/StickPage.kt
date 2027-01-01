package fr.leslignesclaires.kybernow.ui.gamepads

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.model.PadAxes
import fr.leslignesclaires.kybernow.model.StickShown
import fr.leslignesclaires.kybernow.model.StickZones
import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import fr.leslignesclaires.kybernow.ui.cristal.covered
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalInputModeManager
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.focusRing

/*
 * Un stick qui bouge tout seul (docs/manettes.md) : la page le montre, le mesure en deux secondes, et pose un cercle où il ne
 * compte plus. Ce qui se décide est au cœur ([StickZones]) ; ici, le dessin et le chemin d'une vue à l'autre.
 */

/** Où en est la page. */
enum class StickStep { LIST, MEASURE, ADJUST }

/** Le cœur, vu de la page ; l'essai et la vitrine mettent le leur. */
interface StickDesk {
    fun open(slot: Int)
    fun close()
    fun tick(a: PadAxes): StickShown
    fun measure(right: Boolean)
    fun adjust(right: Boolean?)
    fun cancel()
    fun set(slot: Int, right: Boolean, zone: Int)
    fun corrected(slot: Int, a: PadAxes): PadAxes
    /** Le réglage vaut pour cette manette seule, ou pour son modèle. */
    fun onePad(slot: Int): Boolean
}

class CoreDesk(private val z: StickZones) : StickDesk {
    override fun open(slot: Int) = z.open(slot)
    override fun close() = z.close()
    override fun tick(a: PadAxes) = z.tick(a)
    override fun measure(right: Boolean) = z.measure(right)
    override fun adjust(right: Boolean?) = z.adjust(right)
    override fun cancel() = z.cancel()
    override fun set(slot: Int, right: Boolean, zone: Int) = z.set(slot, right, zone)
    override fun corrected(slot: Int, a: PadAxes) = z.corrected(slot, a)
    override fun onePad(slot: Int) = z.onePad(slot)
}

/** L'état de la page. [desk] nul : elle ne montre que ce qu'on lui a mis (vitrine, écrans sans cœur). */
@Stable
class StickFlow(private val desk: StickDesk?) {
    var step by mutableStateOf(StickStep.LIST)
    var right by mutableStateOf(false)
    /** Venu par « Régler les sticks » : on passe d'un stick à l'autre. */
    var choice by mutableStateOf(false)
    var worn by mutableStateOf(false)
    var held by mutableStateOf(false)
    var grew by mutableStateOf(false)
    internal var bits by mutableIntStateOf(0)
    /** Ce que la manette donne, et ce que les jeux reçoivent. Lus au dessin seulement. */
    internal var raw by mutableStateOf(PadAxes.REST)
    internal var sent by mutableStateOf(PadAxes.REST)
    internal var slot = -1
        private set

    /** La manette a donné une position ; avant, on ne sait rien de ses sticks. */
    var heard by mutableStateOf(false)
    /** « Plus tard » : Retour a quitté la proposition ; elle revient quand le stick se pose de nouveau de travers. */
    var later by mutableStateOf(false)
    /** Gardé pour cette manette ; sinon pour toutes celles de son modèle. */
    var onePad by mutableStateOf(true)
    /** Le stick dit au cœur comme étant en réglage. */
    private var adjusting: Boolean? = null
    /** Mesure demandée avant sa première position : elle partira avec elle. */
    private var waiting = false
    /** « Remettre comme avant » s'en va avec la zone : le focus est à redonner. */
    internal var resets by mutableIntStateOf(0)

    val shown get() = StickShown(bits)
    val zone get() = shown.zone(right)

    fun open(at: Int) {
        slot = at
        if (desk == null) return
        bits = 0
        heard = false
        leave()
        adjusting = null
        later = false
        desk.open(at)
        onePad = desk.onePad(at)
    }

    fun close() { slot = -1; desk?.close() }

    /** L'app n'est plus devant : Android n'envoie plus rien, et la dernière position passerait pour un stick immobile. Rien ne se mesure ; la suite attend un nouveau mouvement. */
    fun away() {
        if (desk == null || slot < 0) return
        val at = slot
        val stays = step == StickStep.ADJUST && !worn
        val (side, both) = right to choice
        val kept = bits and 0xFFFF0000.toInt()
        open(at)
        bits = kept
        raw = PadAxes.REST
        sent = PadAxes.REST
        if (stays) { right = side; choice = both; step = StickStep.ADJUST }
    }

    fun tick(a: PadAxes) {
        if (desk == null) return
        heard = true
        if (waiting) { waiting = false; desk.measure(right) }
        // Le cercle ne grandit que sous les yeux de qui le règle.
        val now = right.takeIf { step == StickStep.ADJUST && !worn }
        if (now != adjusting) { adjusting = now; desk.adjust(now) }
        val s = desk.tick(a)
        raw = a
        sent = desk.corrected(slot, a)
        bits = s.bits
        if (s.drifts == null) later = false
        if (step == StickStep.MEASURE) {
            if (s.held) held = true
            if (s.measured || s.worn) { worn = s.worn; step = StickStep.ADJUST }
        }
        if (s.grew == right) grew = true
    }

    fun measure() {
        worn = false; held = false; grew = false
        step = StickStep.MEASURE
        if (heard) desk?.measure(right) else waiting = true
    }

    fun fix(side: Boolean) { right = side; choice = false; measure() }

    /** « Régler les sticks » : celui qui est corrigé d'abord. */
    fun adjust() {
        right = shown.zone(false) == 0 && shown.zone(true) > 0
        choice = true; worn = false; grew = false
        step = StickStep.ADJUST
    }

    fun side(to: Boolean) { right = to; worn = false; grew = false }

    fun set(zone: Int) {
        val z = zone.coerceIn(0, StickZones.MOST)
        desk?.set(slot, right, z)
        bits = if (right) bits and 0x00FFFFFF or (z shl 24) else bits and 0xFF00FFFF.toInt() or (z shl 16)
        grew = false
    }

    /** « Remettre comme avant ». */
    fun reset() { set(0); if (choice) resets++ else leave() }

    fun leave() {
        if (step == StickStep.MEASURE && !waiting) desk?.cancel()
        waiting = false
        step = StickStep.LIST
        choice = false; worn = false; held = false; grew = false
    }
}

/** Le suivi, tant que la page montre cette manette : sa dernière position à chaque image, même quand rien ne bouge ; rien avant la première. */
@Composable
internal fun Following(flow: StickFlow, slot: Int, live: () -> PadLive?) {
    DisposableEffect(flow, slot) {
        if (slot >= 0) flow.open(slot)
        onDispose { if (slot >= 0) flow.close() }
    }
    val window = LocalWindowInfo.current
    val away = { PadMonitor.forget(); flow.away() }
    // Le volet des notifications prend la fenêtre sans arrêter l'app.
    LaunchedEffect(flow, window) { var front = false; snapshotFlow { window.isWindowFocused }.collect { if (front && !it) away(); front = it } }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) { away() }
    LaunchedEffect(flow, slot) { while (slot >= 0) { live()?.takeIf { it.heard }?.let { flow.tick(it.axes) }; delay(16) } }
    // On essaie le stick : il ne fait plus passer d'un bouton à l'autre, la croix et la télécommande si.
    DisposableEffect(flow.step) {
        PadMonitor.sticks = flow.step != StickStep.LIST
        onDispose { PadMonitor.sticks = false }
    }
}

private val DASHES = floatArrayOf(2f, 2.4f)
private const val WANDER = "M-8 4C10-22 34-8 22 14S52 34 30 22"

/**
 * Le cadran d'un stick : le point plein est ce que reçoivent les jeux, le pointillé sa vraie position, le cercle ce qui ne
 * compte plus. [ring] : l'anneau des deux secondes, de 0 à 1.
 */
@Composable
internal fun Dial(flow: StickFlow, modifier: Modifier, right: Boolean = flow.right, zone: Int = flow.shown.zone(right), warn: Boolean = false, wander: Boolean = false, ring: (() -> Float)? = null) {
    val t = texts()
    val p = LocalCristal.current
    val tv = LocalTv.current
    val path = remember { PathParser().parsePathString(WANDER).toPath() }
    fun at(a: PadAxes) = if (right) Offset(a.rx / 32767f, a.ry / 32767f) else Offset(a.lx / 32767f, a.ly / 32767f)
    Spacer(modifier.aspectRatio(1f).semantics { contentDescription = said(t, at(flow.raw), right) }.drawBehind {
        // Le dessin des maquettes : un rayon de 100, dans un carré de 212.
        translate(center.x, center.y) { scale(size.width / 212f, size.width / 212f, Offset.Zero) {
            val raw = at(flow.raw) * 100f
            val sent = at(flow.sent) * 100f
            drawCircle(if (tv) p.surface else p.band, 100f, Offset.Zero)
            drawCircle(p.lineStrong, 100f, Offset.Zero, style = Stroke(1.4f))
            drawLine(p.lineStrong, Offset(-100f, 0f), Offset(100f, 0f), 0.8f)
            drawLine(p.lineStrong, Offset(0f, -100f), Offset(0f, 100f), 0.8f)
            if (zone > 0) { drawCircle(p.accent.copy(alpha = 0.17f), zone.toFloat(), Offset.Zero); drawCircle(p.accent, zone.toFloat(), Offset.Zero, style = Stroke(1.6f)) }
            if (wander) drawPath(path, p.warn.copy(alpha = 0.55f), style = Stroke(1.2f))
            if (sent == Offset.Zero && raw.getDistance() > 2f) drawCircle(p.muted, 5f, raw, style = Stroke(1.2f, pathEffect = PathEffect.dashPathEffect(DASHES)))
            if (warn) drawCircle(p.warn, 10f, raw, style = Stroke(1.4f))
            if (flow.heard) drawCircle(if (warn) p.warn else p.text, 5f, if (warn) raw else sent)
            ring?.let { drawArc(p.accent, -90f, 360f * it(), false, Offset(-100f, -100f), Size(200f, 200f), style = Stroke(4f)) }
        } }
    })
}

/** « Stick gauche, 14 % du centre, à droite ». */
internal fun said(t: fr.leslignesclaires.kybernow.ui.cristal.Texts, at: Offset, right: Boolean): String {
    val name = t.games(if (right) "controllers.rightStick" else "controllers.leftStick")
    val far = hypot(at.x, at.y)
    if (far < 0.02f) return t.games("stickFix.centred", "s" to name)
    val side = ((atan2(at.y, at.x) / PI * 2).roundToInt() + 4) % 4
    return t.games("stickFix.fromTheCentre", "s" to name, "x" to "${(far * 100).roundToInt()}", "d" to t.games("stickFix.dir.$side"))
}

/** À la télé, à côté de la liste : le stick qui bouge tout seul, et de quoi le corriger. */
@Composable
internal fun DriftTv(flow: StickFlow, right: Boolean, signs: PadSigns) {
    val t = texts()
    val p = LocalCristal.current
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth().height(560.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            PadDrawing(signs, { PadLive(0, emptySet(), flow.raw) }, Modifier.width(600.dp), warn = if (right) fr.leslignesclaires.kybernow.core.Pad.RIGHT_STICK else fr.leslignesclaires.kybernow.core.Pad.LEFT_STICK)
            Dial(flow, Modifier.size(360.dp), right, warn = true)
        }
        KText(t.games(if (right) "stickFix.drifting.theRightStickMovesOn" else "stickFix.drifting.theLeftStickMovesOn"), KnStyle.title(46f), Modifier.padding(top = 8.dp).semantics { liveRegion = LiveRegionMode.Polite })
        KText(t.games(if (right) "stickFix.driftingHelp.nobodyIsTouchingItAndIt" else "stickFix.driftingHelp.nobodyIsTouchingItAnd"), KnStyle.body(28f), Modifier.padding(top = 14.dp, bottom = 40.dp).widthIn(max = 896.dp), p.textSecond)
    }
}

/** À la télé, tout l'écran : « Lâchez les sticks », deux secondes. */
@Composable
internal fun MeasuringTv(flow: StickFlow) {
    val t = texts()
    val p = LocalCristal.current
    val calm = LocalReduced.current
    Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
        Dial(flow, Modifier.size(470.dp), zone = 0, wander = flow.held) { flow.shown.done.let { if (calm) (it * 4).toInt() / 4f else it } }
        KText(t.games(if (!flow.heard) "stickFix.moveTheStickThenLet" else if (flow.held) "stickFix.theStickMovedWhileMeasuring" else "stickFix.letGoOfTheSticks"), KnStyle.title(76f, tracking = -0.03f), Modifier.padding(top = 54.dp).semantics { liveRegion = LiveRegionMode.Assertive }, title = true, align = 0)
        KText(t.games(if (!flow.heard) "stickFix.thisControllerHasntSentAnything" else if (flow.held) "stickFix.putTheControllerDownWithout" else "stickFix.putTheControllerDownOne"), KnStyle.body(32f), Modifier.padding(top = 20.dp), p.textSecond, align = 0)
    }
}

/** À la télé, tout l'écran : le stick corrigé, sain, ou usé. */
@Composable
internal fun AdjustingTv(flow: StickFlow, name: String) {
    val t = texts()
    fun z(k: String, vararg v: Pair<String, String>) = t.games("stickFix.$k", *v)
    val p = LocalCristal.current
    val main = remember { FocusRequester() }
    ArrivalFocus(main, flow.worn, flow.resets)
    val zone = flow.zone
    Row(Modifier.fillMaxSize().padding(start = 150.dp, end = 130.dp), Arrangement.spacedBy(120.dp), Alignment.CenterVertically) {
        Dial(flow, Modifier.size(600.dp), warn = flow.worn)
        Column(Modifier.weight(1f)) {
            if (flow.choice) Row(Modifier.offset(x = (-4).dp).padding(bottom = 26.dp), Arrangement.spacedBy(4.dp)) {
                for (side in listOf(false, true)) TvButton(t.games(if (side) "controllers.rightStick" else "controllers.leftStick"), { flow.side(side) }, look = TvLook.Choice, active = side == flow.right)
            }
            val title = when {
                flow.worn -> z("thisStickIsWornOut")
                zone > 0 -> z(if (flow.right) "fixed.theRightStickIsFixed" else "fixed.theLeftStickIsFixed")
                else -> t.games(if (flow.right) "controllers.rightStick" else "controllers.leftStick")
            }
            KText(title, KnStyle.title(62f, tracking = -0.03f), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, wrap = Wrap.Balance, title = true)
            KText(z(if (flow.worn) "atRestItStopsToo" else if (zone > 0) "whateverMovesInsideTheCircle" else if (flow.heard) "itComesBackToThe" else "thisControllerHasntSentAnything"), KnStyle.body(29f, leading = 1.42f), Modifier.padding(top = 22.dp), p.textSecond)
            if (!flow.worn) {
                Row(Modifier.fillMaxWidth().padding(top = 48.dp), Arrangement.SpaceBetween) {
                    KText(z("circleSize"), KnStyle.body(29f, 620), Modifier.alignByBaseline())
                    KText(z("orDeadZone"), KnStyle.body(25f), Modifier.alignByBaseline(), p.muted)
                }
                CircleSize(flow, zone)
            }
            // Trois boutons sur une ligne : ils mordent un peu sur la marge, comme dans les maquettes.
            Row(Modifier.padding(top = 34.dp).wrapContentWidth(Alignment.Start, unbounded = true), Arrangement.spacedBy(18.dp)) {
                val again = @Composable { m: Modifier, look: TvLook -> TvButton(z(if (zone > 0 || flow.worn) "measureAgain" else "measureAnyway"), { flow.measure() }, m, look) }
                if (flow.worn) { again(Modifier.focusRequester(main), TvLook.Primary); TvButton(z("done"), flow::leave) }
                else {
                    TvButton(z("done"), flow::leave, Modifier.focusRequester(main), TvLook.Primary)
                    again(Modifier, TvLook.Outline)
                    if (zone > 0) TvButton(z("putItBackAsIt"), flow::reset)
                }
            }
            if (!flow.worn && zone > 0) KText(z(if (flow.grew) "itSettledALittleFurther" else "tryItMoveTheStick") + "\n" + (if (flow.onePad) z("keptForThisControllerOn", "a" to z("thisTv")) else z("appliesToAllYourControllers", "n" to name, "a" to z("thisTv"))), KnStyle.body(25f, leading = 1.42f), Modifier.padding(top = 44.dp).semantics { liveRegion = LiveRegionMode.Polite }, p.muted)
        }
    }
}

/** « Taille du cercle » : gauche et droite, un pour cent à la fois. */
@Composable
private fun CircleSize(flow: StickFlow, zone: Int) {
    val t = texts()
    val p = LocalCristal.current
    val said = if (t.french) "$zone\u00a0%" else "$zone%"
    val hold = covered()
    // Le contour du focus déborde de 14 de chaque côté : la barre, elle, s'aligne sur le texte.
    Row(Modifier.padding(top = 14.dp).wrapContentWidth(Alignment.Start, unbounded = true).offset(x = (-14).dp).width(948.dp), Arrangement.spacedBy(26.dp), Alignment.CenterVertically) {
        TvPressable({}, Modifier.weight(1f).onPreviewKeyEvent { e ->
            if (e.key != Key.DirectionLeft && e.key != Key.DirectionRight) return@onPreviewKeyEvent false
            if (e.type == KeyEventType.KeyDown && !hold()) flow.set(zone + if (e.key == Key.DirectionRight) 1 else -1)
            true
        }.semantics {
            stateDescription = said
            progressBarRangeInfo = ProgressBarRangeInfo(zone.toFloat(), 0f..StickZones.MOST.toFloat(), StickZones.MOST - 1)
            setProgress { flow.set(it.roundToInt()); true }
        }, label = t.games("stickFix.circleSize")) { f ->
            Box(Modifier.fillMaxWidth().height(64.dp).ground(Color.Transparent, CutShape(12.dp), if (f) p.text else Color.Transparent, 4.dp).padding(horizontal = 14.dp), Alignment.Center) {
                Spacer(Modifier.fillMaxWidth().height(12.dp).drawBehind {
                    val r = CornerRadius(6.dp.toPx())
                    val w = size.width * zone / StickZones.MOST
                    drawRoundRect(p.lineStrong, cornerRadius = r)
                    drawRoundRect(p.accent, size = Size(w, size.height), cornerRadius = r)
                    drawCircle(Color.White, 19.dp.toPx(), Offset(w, size.height / 2))
                })
            }
        }
        KText(said, KnStyle.mono(27.52f, 500), Modifier.width(88.dp), align = 1, spoken = "")
    }
}

// Au téléphone et à la tablette : un écran à la fois, sous le cadran.

@Composable
internal fun StickHand(flow: StickFlow, pad: Gamepad, back: () -> Unit, tryIt: () -> Unit) {
    val t = texts()
    fun z(k: String, vararg v: Pair<String, String>) = t.games("stickFix.$k", *v)
    val p = LocalCristal.current
    val calm = LocalReduced.current
    val drift = flow.shown.drifts.takeIf { flow.step == StickStep.LIST }
    val side = drift ?: flow.right
    val zone = flow.zone
    val stick = t.games(if (side) "controllers.rightStick" else "controllers.leftStick")
    val ring: (() -> Float)? = if (flow.step == StickStep.MEASURE) ({ flow.shown.done.let { if (calm) (it * 4).toInt() / 4f else it } }) else null
    val dial = @Composable { m: Modifier -> Dial(flow, m, side, if (flow.step == StickStep.ADJUST && !flow.worn) zone else 0, warn = drift != null || flow.worn, wander = flow.step == StickStep.MEASURE && flow.held, ring = ring) }
    // Couché, manette accrochée : le cadran d'un côté, de quoi agir de l'autre, sans rien faire défiler.
    val words = @Composable { flat: Boolean ->
        val lean = if (flat) -1 else 0
        Column(Modifier.widthIn(max = 420.dp).fillMaxWidth(), horizontalAlignment = if (flat) Alignment.Start else Alignment.CenterHorizontally) {
            val (title, text) = when {
                drift != null -> z(if (drift) "drifting.theRightStickMovesOn" else "drifting.theLeftStickMovesOn") to z(if (drift) "driftingHelp.nobodyIsTouchingItAndIt" else "driftingHelp.nobodyIsTouchingItAnd")
                flow.step == StickStep.MEASURE && !flow.heard -> z("moveTheStickThenLet") to z("thisControllerHasntSentAnything")
                flow.step == StickStep.MEASURE && flow.held -> z("theStickMovedWhileMeasuring") to z("putTheControllerDownWithout")
                flow.step == StickStep.MEASURE -> z("letGoOfTheSticks") to z("putTheControllerDownOne")
                flow.worn -> z("thisStickIsWornOut") to z("atRestItStopsToo")
                zone > 0 -> z(if (side) "fixed.theRightStickIsFixed" else "fixed.theLeftStickIsFixed") to z("whateverMovesInsideTheCircle")
                else -> stick to z(if (flow.heard) "itComesBackToThe" else "thisControllerHasntSentAnything")
            }
            Column(Modifier.semantics(mergeDescendants = true) { liveRegion = if (flow.step == StickStep.MEASURE) LiveRegionMode.Assertive else LiveRegionMode.Polite }, horizontalAlignment = if (flat) Alignment.Start else Alignment.CenterHorizontally) {
                KText(title, KnStyle.title(27f, 1.1f), wrap = Wrap.Balance, title = true, align = lean)
                KText(text, KnStyle.body(16.5f, leading = 1.42f), Modifier.padding(top = 12.dp), p.textSecond, align = lean)
            }
            val wide = Modifier.padding(top = 12.dp).fillMaxWidth()
            val first = Modifier.padding(top = 26.dp).fillMaxWidth()
            @Composable fun big(title: String, go: () -> Unit, kind: Kind = Kind.Outline) = KButton(title, go, if (kind == Kind.Primary) first else wide, kind, height = 54.dp, text = 17f, ink = if (kind == Kind.Bare) p.accent else Color.Unspecified)
            when {
                drift != null -> { big(z("fixThisStick"), { flow.fix(drift) }, Kind.Primary); big(t.games("controllers.tryEveryButton"), tryIt) }
                flow.step == StickStep.MEASURE -> big(t.games("common.cancel"), flow::leave, Kind.Bare)
                flow.worn -> { big(z("measureAgain"), flow::measure, Kind.Primary); big(z("done"), flow::leave) }
                else -> {
                    if (flow.choice) big(t.games(if (side) "controllers.leftStick" else "controllers.rightStick"), { flow.side(!side) }, Kind.Bare)
                    Row(Modifier.fillMaxWidth().padding(top = 26.dp, bottom = 4.dp), Arrangement.SpaceBetween) {
                        KText(z("circleSize"), KnStyle.body(16f, 620)); KText(z("orDeadZone"), KnStyle.body(16f), color = p.muted)
                    }
                    CircleTouch(flow, zone)
                    big(z("done"), flow::leave, Kind.Primary)
                    if (zone > 0) big(z("putItBackAsIt"), flow::reset, Kind.Bare) else big(z("measureAnyway"), flow::measure)
                }
            }
            val here = z(if (androidx.compose.ui.platform.LocalConfiguration.current.smallestScreenWidthDp >= 600) "thisTablet" else "thisPhone")
            val foot = when {
                drift != null -> pad.name
                flow.step != StickStep.ADJUST || flow.worn || zone == 0 -> ""
                else -> (if (flow.grew) z("itSettledALittleFurther") + "\n" else "") + if (flow.onePad) z("keptForThisControllerOn", "a" to here) else z("appliesToAllYourControllers", "n" to pad.name, "a" to here)
            }
            if (foot.isNotEmpty()) KText(foot, KnStyle.body(14.5f), Modifier.padding(top = 10.dp).semantics { liveRegion = LiveRegionMode.Polite }, p.muted, align = lean)
        }
    }
    val leave = @Composable { KButton(t.games("controllers.controllers"), back, Modifier.offset(x = (-16).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val high = maxHeight
        if (maxWidth > high && high < 520.dp) Row(Modifier.fillMaxSize().padding(horizontal = 24.dp), Arrangement.spacedBy(32.dp)) {
            Column(Modifier.fillMaxHeight().padding(top = 8.dp, bottom = 12.dp)) {
                leave()
                Box(Modifier.weight(1f).width(minOf(236.dp, high - 76.dp)), Alignment.Center) { dial(Modifier.fillMaxWidth()) }
            }
            Box(Modifier.weight(1f).fillMaxHeight(), Alignment.Center) { Box(Modifier.verticalScroll(rememberScrollState()).padding(vertical = 12.dp)) { words(true) } }
        } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp).padding(top = 8.dp, bottom = 40.dp)) {
            leave()
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                dial(Modifier.padding(top = 26.dp, bottom = 30.dp).size(236.dp))
                words(false)
            }
        }
    }
}

/** La barre au doigt : glisser de côté, ou toucher sans bouger ; un doigt qui fait défiler la page ne règle rien. Au clavier, les flèches. */
@Composable
private fun CircleTouch(flow: StickFlow, zone: Int) {
    val t = texts()
    val p = LocalCristal.current
    val said = if (t.french) "$zone\u00a0%" else "$zone%"
    val name = t.games("stickFix.circleSize")
    val i = remember { MutableInteractionSource() }
    val focused by i.collectIsFocusedAsState()
    // Elle lit le doigt elle-même : à elle de ne rien prendre quand la page vient de changer dessous.
    val hold by rememberUpdatedState(covered())
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        Spacer(
            Modifier.weight(1f).height(48.dp).focusRing(focused && LocalInputModeManager.current.inputMode == InputMode.Keyboard, p.accent, 8.dp, 2.dp)
                .onKeyEvent { e ->
                    val d = when (e.key) { Key.DirectionLeft, Key.Minus -> -1; Key.DirectionRight, Key.Plus -> 1; else -> return@onKeyEvent false }
                    if (e.type == KeyEventType.KeyDown && !hold()) flow.set(flow.zone + d)
                    true
                }
                .focusable(interactionSource = i)
                .semantics { contentDescription = name; stateDescription = said; progressBarRangeInfo = ProgressBarRangeInfo(zone.toFloat(), 0f..StickZones.MOST.toFloat(), StickZones.MOST - 1); setProgress { flow.set(it.roundToInt()); true } }
                .pointerInput(flow) {
                    awaitEachGesture {
                        val d = awaitFirstDown()
                        if (hold()) return@awaitEachGesture
                        val w = 26.dp.toPx()
                        fun at(x: Float) = flow.set((((x - w / 2) / (size.width - w)).coerceIn(0f, 1f) * StickZones.MOST).roundToInt())
                        val slide = awaitHorizontalTouchSlopOrCancellation(d.id) { c, _ -> at(c.position.x); c.consume() }
                        if (slide != null) horizontalDrag(slide.id) { at(it.position.x); it.consume() }
                        else currentEvent.changes.firstOrNull { it.id == d.id }?.let { if (it.changedToUp()) { at(it.position.x); it.consume() } }
                    }
                }.drawBehind {
                    val w = 26.dp.toPx()
                    val h = 6.dp.toPx()
                    val x = w / 2 + (size.width - w) * zone / StickZones.MOST
                    val y = (size.height - h) / 2
                    drawRoundRect(p.line, Offset(0f, y), Size(size.width, h), CornerRadius(h / 2))
                    drawRoundRect(p.fill, Offset(0f, y), Size(x, h), CornerRadius(h / 2))
                    drawCircle(p.accent, w / 2 + 2.dp.toPx(), Offset(x, center.y))
                    drawCircle(p.surface, w / 2, Offset(x, center.y))
                },
        )
        KText(said, KnStyle.mono(14f, 500), Modifier.width(44.dp), align = 1, spoken = "")
    }
}
