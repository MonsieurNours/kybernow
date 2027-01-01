@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package fr.leslignesclaires.kybernow.ui.gamepads

import fr.leslignesclaires.kybernow.ui.cristal.Held
import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import android.view.KeyEvent
import android.view.MotionEvent
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Pad
import fr.leslignesclaires.kybernow.model.Gamepad
import fr.leslignesclaires.kybernow.model.Gamepads
import fr.leslignesclaires.kybernow.model.PadAxes
import fr.leslignesclaires.kybernow.model.PadLink
import fr.leslignesclaires.kybernow.model.StickZones
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch

/** État en direct d'une manette pour l'écran de test (nourri par l'activité). */
data class PadLive(val deviceId: Int, val buttons: Set<Int>, val axes: PadAxes, /** Ses sticks ont déjà donné leur position ; sinon [axes] ne dit rien d'eux. */ val heard: Boolean = false)

object PadMonitor {
    @Volatile var active = false
    /** Les touches s'essaient : elles ne pilotent plus l'app. */
    @Volatile var trying = false
    /** Un stick se mesure ou se règle : le pousser ne fait plus passer d'un bouton à l'autre. */
    @Volatile var sticks = false
    private val _live = MutableStateFlow<PadLive?>(null)
    /** La dernière manette qui a parlé. */
    val live = _live.asStateFlow()
    private val _all = MutableStateFlow<Map<Int, PadLive>>(emptyMap())
    /** Chacune, par appareil d'Android : une autre qui bouge n'efface pas la position de celle qu'on regarde. */
    val all = _all.asStateFlow()

    private fun of(deviceId: Int) = _all.value[deviceId] ?: PadLive(deviceId, emptySet(), PadAxes.REST)
    private fun put(p: PadLive) { _all.value += p.deviceId to p; _live.value = p }

    /** La page s'ouvre : ce qu'elle savait d'une visite d'avant ne vaut plus. */
    fun start() { _all.value = emptyMap(); active = true }
    fun stop() { active = false }
    /** L'app n'est plus devant : ni position, ni touche tenue ne valent plus. */
    fun forget() { _all.value = emptyMap(); _live.value = null }

    fun key(e: KeyEvent) {
        // Une flèche qu'Android tire du stick, un Retour qu'il tire de B : la page montrerait une touche que personne ne tient.
        if (active && Gamepads.isGamepadEvent(e) && !Gamepads.madeUp(e)) press(e.deviceId, e.keyCode, e.action == KeyEvent.ACTION_DOWN)
    }

    internal fun press(deviceId: Int, keyCode: Int, down: Boolean) {
        val b = Gamepads.button(keyCode).takeIf { it >= 0 } ?: Gamepads.digitalTrigger(keyCode).let { if (it >= 0) 100 + it else return }
        val cur = of(deviceId)
        put(cur.copy(buttons = if (down) cur.buttons + b else cur.buttons - b))
    }

    /** Une flèche tirée du stick que l'on règle : à ne pas donner à la page. Celle d'une croix en chapeau, si. */
    fun swallows(e: KeyEvent) = sticks && e.action == KeyEvent.ACTION_DOWN && Gamepads.madeUp(e) && Gamepads.isDpad(e.keyCode) && of(e.deviceId).axes.let { it.hatX == 0 && it.hatY == 0 }

    fun motion(e: MotionEvent) {
        if (!active) return
        // La vraie position, zone posée ou non : sinon la dérive se cacherait sous la zone que la manette déclare.
        moved(e.deviceId, PadAxes.read(e, StickZones.LEFT or StickZones.RIGHT))
    }

    internal fun moved(deviceId: Int, axes: PadAxes) = put(of(deviceId).copy(axes = axes, heard = true))
}

/** « Manettes » : chaque manette est un joueur ; la choisir, l'essayer, la faire vibrer. */
@Composable
fun GamepadsScreen(onBack: () -> Unit) {
    val app = KyberNowApp.instance
    val pads by app.gamepads.pads.collectAsState()
    // Les vraies manettes : la manette à l'écran n'existe qu'en session. L'état des touches n'est lu qu'au dessin.
    val all by PadMonitor.all.collectAsState()
    GamepadsContent(pads.filterNot { it.onScreen }, { PadMonitor.live.value }, app.gamepads::test, onBack, live = PadMonitor.live.collectAsState(), sticks = remember { StickFlow(CoreDesk(app.gamepads.zones)) }, of = { all[it] })
}

private val Gamepad.signs get() = if (sony) PadSigns.PLAYSTATION else if (nintendo) PadSigns.NINTENDO else PadSigns.XBOX

/** Toutes les touches d'une manette. */
private val KEYS = setOf(Pad.A, Pad.B, Pad.X, Pad.Y, Pad.L1, Pad.R1, PAD_L2, PAD_R2, Pad.LEFT_STICK, Pad.RIGHT_STICK, Pad.UP, Pad.DOWN, Pad.LEFT, Pad.RIGHT, Pad.START, Pad.BACK, Pad.GUIDE)

/** `test(manette, moteur)` : 0 gauche, 1 droit, 2 les deux. [last] : la dernière touche reçue ; [live] : la même, pour le dessin. */
@Composable
fun GamepadsContent(pads: List<Gamepad>, last: () -> PadLive?, test: (Int, Int) -> Unit, onBack: () -> Unit, trying: Boolean = false, live: State<PadLive?> = remember { mutableStateOf(last()) }, first: Int? = null, sticks: StickFlow = remember { StickFlow(null) }, of: (Int) -> PadLive? = { id -> live.value?.takeIf { it.deviceId == id } }) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val p = LocalCristal.current
    val form = Form.of(maxWidth, maxHeight, LocalTv.current)
    var chosen by rememberSaveable { mutableStateOf(first) }
    var tries by rememberSaveable { mutableStateOf(trying) }
    val pad = pads.firstOrNull { it.deviceId == chosen } ?: pads.firstOrNull { it.deviceId == last()?.deviceId } ?: pads.firstOrNull()
    val mine = { pad?.let { of(it.deviceId) } }
    // Choisie en arrivant : une autre qui bouge ne prend pas sa place, surtout pas au milieu d'une mesure.
    LaunchedEffect(pad?.deviceId) { if (pad != null) chosen = pad.deviceId }
    // À la main, un stick qui bouge tout seul prend la page ; Retour la rend à la liste.
    val alone = form != Form.Tv && sticks.step == StickStep.LIST && sticks.shown.drifts != null && !sticks.later
    BackHandler { if (tries) tries = false else if (sticks.step != StickStep.LIST) sticks.leave() else if (alone) sticks.later = true else onBack() }
    if (pad != null) Following(sticks, pad.slot, mine)
    LaunchedEffect(pad == null) { if (pad == null) tries = false }
    Box(Modifier.fillMaxSize().drawBehind { drawRect(p.background) }.then(if (form == Form.Tv) Modifier else Modifier.windowInsetsPadding(WindowInsets.safeDrawing))) {
        // La proposition et la fin d'une mesure changent la page toutes seules, sous le doigt ou pendant un OK.
        Held(alone to sticks.step) {
            when {
                pad == null -> Nothing(form, onBack)
                tries -> Trying(pad, form, mine) { tries = false }
                form != Form.Tv && (alone || sticks.step != StickStep.LIST) -> StickHand(sticks, pad, { if (alone) sticks.later = true else sticks.leave() }) { tries = true }
                sticks.step == StickStep.MEASURE -> MeasuringTv(sticks)
                sticks.step == StickStep.ADJUST -> AdjustingTv(sticks, pad.name)
                else -> Pads(pads, pad, form, mine, test, onBack, { chosen = it.deviceId }, sticks) { tries = true }
            }
        }
    }
}

@Composable
private fun Pads(pads: List<Gamepad>, pad: Gamepad, form: Form, live: () -> PadLive?, test: (Int, Int) -> Unit, back: () -> Unit, choose: (Gamepad) -> Unit, sticks: StickFlow, tryIt: () -> Unit) {
    val t = texts()
    fun g(k: String, vararg v: Pair<String, String>) = t.games("controllers.$k", *v)
    val p = LocalCristal.current
    val tv = form == Form.Tv
    val scope = rememberCoroutineScope()
    val first = remember { FocusRequester() }
    if (tv) ArrivalFocus(first)
    val drift = sticks.shown.drifts
    // « Corriger ce stick » s'en va quand le stick revient au centre : le focus passe à son voisin.
    val beside = remember { FocusRequester() }
    var onFix by remember { mutableStateOf(false) }
    var moves by remember { mutableIntStateOf(0) }
    if (tv) LaunchedEffect(drift == null) { if (drift == null && onFix) { onFix = false; moves++ } }
    if (moves > 0) ArrivalFocus(beside, moves)
    // « Faire vibrer » : un moteur, l'autre, puis les deux, et la page dit lequel.
    val motors = listOf(stringResource(R.string.gamepads_left_low), stringResource(R.string.gamepads_right_high), stringResource(R.string.gamepads_both))
    var motor by remember(pad.deviceId) { mutableIntStateOf(-1) }
    val shake = {
        if (motor < 0) scope.launch { for (m in if (pad.motors >= 2) 0..2 else 2..2) { motor = m; test(pad.deviceId, m); delay(850) }; motor = -1 }
        Unit
    }
    val list = @Composable {
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
            for (i in 0..3) { val at = pads.firstOrNull { it.slot == i }; Player(i, at, pad, choose, if (at?.deviceId == pad.deviceId) Modifier.focusRequester(first) else Modifier) }
            pads.filter { it.slot < 0 }.forEach { w ->
                Row(Modifier.padding(top = if (tv) 8.dp else 4.dp), Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                    Picto(Icons.pad, if (tv) 34.dp else 20.dp, Modifier.padding(top = 2.dp), p.warn)
                    KText(g("isWaitingForASlot", "n" to w.name) + ". " + g("fourPlayersAtMostIt"), KnStyle.body(if (tv) 25f else 15f, leading = 1.35f), color = p.textSecond)
                }
            }
        }
    }
    val words = if (motor >= 0) motors[motor] else if (pad.motors == 1) g("pressTheButtonLightsUp") + " " + stringResource(R.string.gamepads_one_motor_help) else g("pressTheButtonLightsUp")
    val status = @Composable { m: Modifier -> KText(words, KnStyle.body(if (tv) 28f else 15.5f), m.semantics { liveRegion = LiveRegionMode.Polite }, p.textSecond, align = 0) }
    if (tv) {
        Column(Modifier.offset(90.dp, 84.dp).width(640.dp)) {
            KText(g("controllers"), KnStyle.title(64f, tracking = -0.03f), title = true)
            KText(g("eachControllerIsAPlayer"), KnStyle.body(28f), Modifier.padding(top = 16.dp, bottom = 34.dp), p.muted)
            list()
            // La manette choisie, même si rien ne dérive : mesurer quand même, ou revenir sur un réglage.
            if (pad.slot >= 0) TvButton(t.games("stickFix.adjustTheSticks"), sticks::adjust, Modifier.padding(top = 18.dp).offset(x = (-24).dp), TvLook.Action)
        }
        Column(Modifier.offset(800.dp, 84.dp).size(1030.dp, 920.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            if (drift != null) DriftTv(sticks, drift, pad.signs)
            else {
                Box(Modifier.weight(1f), Alignment.Center) { PadDrawing(pad.signs, live, Modifier.width(940.dp)) }
                Box(Modifier.heightIn(min = 82.dp).padding(horizontal = 40.dp)) { status(Modifier) }
            }
            // Les mêmes boutons quand le stick se met à dériver : celui qui a le focus le garde.
            Row(Modifier.align(if (drift != null) Alignment.Start else Alignment.CenterHorizontally).padding(top = if (drift != null) 0.dp else 14.dp), Arrangement.spacedBy(18.dp), Alignment.CenterVertically) {
                if (drift != null) TvButton(t.games("stickFix.fixThisStick"), { sticks.fix(drift) }, Modifier.onFocusChanged { if (it.isFocused) onFix = true else if (sticks.shown.drifts != null) onFix = false }, TvLook.Primary)
                key("essai") { TvButton(g("tryEveryButton"), tryIt, Modifier.focusRequester(beside), look = if (drift != null) TvLook.Outline else TvLook.Primary) }
                if (pad.motors > 0) TvButton(g("testRumble"), shake, icon = Icons.vibre.takeIf { drift == null }, enabled = motor < 0) else KText(stringResource(if (pad.rumbles) R.string.gamepads_no_access else R.string.gamepads_no_rumble), KnStyle.body(26f), color = p.muted)
            }
        }
    } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (form == Form.Phone) 20.dp else 36.dp).padding(top = 8.dp, bottom = 40.dp)) {
        KButton(t.link("start.common.back"), back, Modifier.offset(x = (-12).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f)
        val head = @Composable {
            KText(g("controllers"), KnStyle.title(if (form == Form.Phone) 32f else 36f), title = true)
            KText(g("eachControllerIsAPlayer"), KnStyle.body(16f), Modifier.padding(top = 5.dp, bottom = 18.dp), p.muted)
        }
        val side = @Composable {
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                PadDrawing(pad.signs, live, Modifier.widthIn(max = 560.dp).fillMaxWidth())
                Box(Modifier.heightIn(min = 48.dp).padding(top = 10.dp)) { status(Modifier) }
                FlowRow(Modifier.padding(top = 12.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                    KButton(g("tryEveryButton"), tryIt, kind = Kind.Primary)
                    if (pad.slot >= 0) KButton(t.games("stickFix.adjustTheSticks"), sticks::adjust)
                    if (pad.motors > 0) KButton(g("testRumble"), shake, icon = Icons.vibre, enabled = motor < 0) else KText(stringResource(if (pad.rumbles) R.string.gamepads_no_access else R.string.gamepads_no_rumble), KnStyle.body(15f), color = p.muted)
                }
            }
        }
        if (form == Form.Phone || form == Form.TabletPortrait) { head(); list(); Spacer(Modifier.height(26.dp)); side() }
        else Row(horizontalArrangement = Arrangement.spacedBy(36.dp)) { Column(Modifier.weight(0.42f)) { head(); list() }; Box(Modifier.weight(0.58f)) { side() } }
    }
}

/** Une place : son joueur, sa manette, sa liaison, sa batterie ; libre, comment la prendre. */
@Composable
private fun Player(slot: Int, pad: Gamepad?, chosen: Gamepad, choose: (Gamepad) -> Unit, modifier: Modifier) {
    val t = texts()
    fun g(k: String, vararg v: Pair<String, String>) = t.games("controllers.$k", *v)
    val p = LocalCristal.current
    val tv = LocalTv.current
    val active = pad != null && pad.deviceId == chosen.deviceId
    val link = pad?.let { if (it.builtIn) stringResource(R.string.gamepads_builtin) else g(if (it.link == PadLink.USB) "usb" else "bluetooth") } ?: g("turnOnAControllerTo")
    val row = @Composable { f: Boolean ->
        val ink = if (f) Color(0xFF05070A) else if (pad == null) p.muted else p.text
        val soft = if (f) Color(0xFF3E4B55) else p.muted
        Row(
            Modifier.fillMaxWidth().ground(if (f) p.text else if (active) p.accent.copy(alpha = 0.09f) else Color.Transparent, CutShape(if (tv) 16.dp else 12.dp), if (f) Color.Transparent else if (active) p.accent else if (pad == null) p.line else p.lineStrong, if (tv) (if (active) 3.dp else 2.dp) else if (active) 1.5.dp else 1.dp)
                .heightIn(min = if (tv) 116.dp else 64.dp).padding(start = if (tv) 22.dp else 12.dp, end = if (tv) 28.dp else 14.dp, top = 8.dp, bottom = 8.dp),
            Arrangement.spacedBy(if (tv) 24.dp else 14.dp), Alignment.CenterVertically,
        ) {
            Box(Modifier.size(if (tv) 66.dp else 40.dp).ground(if (pad == null) p.surface else p.fill, CutShape(if (tv) 9.dp else 6.dp, if (tv) 14.dp else 8.dp)), Alignment.Center) { KText(g("p", "x" to "${slot + 1}"), KnStyle.mono(if (tv) 25f else 15f, 500, 1f), color = if (pad == null) p.muted else p.onFill, shaded = false) }
            Column(Modifier.weight(1f)) {
                KText(pad?.name ?: g("freeSlot"), KnStyle.body(if (tv) 30f else 16.5f, if (pad == null) 550 else 620, 1.2f), color = ink, maxLines = 2)
                KText(link, KnStyle.body(if (tv) 24f else 14.5f, leading = 1.3f), color = soft)
            }
            pad?.battery?.let { b -> Battery(b, ink, f) }
        }
    }
    if (pad == null) return Box(Modifier.semantics(mergeDescendants = true) {}) { row(false) }
    val said = listOfNotNull(g("p", "x" to "${slot + 1}"), pad.name, link, pad.battery?.let { g("battery", "x" to "$it") }).joinToString(", ")
    if (tv) TvPressable({ choose(pad) }, modifier, label = said, selected = active) { f -> row(f) }
    else Pressable({ choose(pad) }, Modifier.fillMaxWidth(), role = Role.RadioButton, label = said, focus = FocusLook(12.dp), selected = active) { row(false) }
}

@Composable
private fun Battery(level: Int, ink: Color, focused: Boolean) {
    val p = LocalCristal.current
    val tv = LocalTv.current
    val low = level < 50
    val fill = if (focused) (if (low) Color(0xFFA86A00) else Color(0xFF138A4E)) else if (low) p.warn else p.ok
    Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 7.dp), verticalAlignment = Alignment.CenterVertically) {
        val k = if (tv) 1f else 0.6f
        Box(Modifier.size((46 * k).dp, (23 * k).dp).ground(Color.Transparent, CutShape((5 * k).dp), ink, (2 * k).dp).padding((4 * k).dp)) { Spacer(Modifier.fillMaxHeight().fillMaxWidth(level / 100f).drawBehind { drawRect(fill) }) }
        KText(if (texts().french) "$level\u00a0%" else "$level%", KnStyle.mono(if (tv) 22f else 13f, 500, 1f, -0.03f), color = ink, spoken = "")
    }
}

/** Aucune manette : comment en allumer une. */
@Composable
private fun Nothing(form: Form, back: () -> Unit) {
    val t = texts()
    fun g(k: String) = t.games("controllers.$k")
    val p = LocalCristal.current
    val tv = form == Form.Tv
    val words = @Composable { m: Modifier ->
        Column(m) {
            KText(g("noController"), KnStyle.title(if (tv) 72f else 32f), wrap = Wrap.Balance, title = true)
            KText(g("turnOneOnOrPlug"), KnStyle.body(if (tv) 32f else 16f), Modifier.padding(top = if (tv) 20.dp else 8.dp))
            Column(Modifier.padding(top = if (tv) 38.dp else 20.dp)) {
                val line = Modifier.fillMaxWidth().drawBehind { drawRect(p.line, size = Size(size.width, (if (tv) 2 else 1).dp.toPx())) }
                for (k in listOf("dualsenseHoldCreateAndPs", "xboxHoldThePairingButton")) KText(g("profiles.$k"), KnStyle.body(if (tv) 28f else 15.5f, 560), line.padding(vertical = if (tv) 20.dp else 12.dp))
                KText(g("profiles.whenItsLightFlashesFast"), KnStyle.body(if (tv) 27f else 15f), line.padding(top = if (tv) 16.dp else 12.dp), p.muted)
            }
        }
    }
    if (tv) Row(Modifier.fillMaxSize().padding(start = 90.dp, end = 110.dp), Arrangement.spacedBy(70.dp), Alignment.CenterVertically) { PadDrawing(PadSigns.PLAYSTATION, { null }, Modifier.width(940.dp).alpha(0.42f)); words(Modifier.weight(1f)) }
    else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (form == Form.Phone) 20.dp else 36.dp).padding(top = 8.dp, bottom = 40.dp)) {
        KButton(t.link("start.common.back"), back, Modifier.offset(x = (-12).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f)
        PadDrawing(PadSigns.PLAYSTATION, { null }, Modifier.align(Alignment.CenterHorizontally).padding(vertical = 16.dp).widthIn(max = 420.dp).fillMaxWidth().alpha(0.42f))
        words(Modifier.widthIn(max = 620.dp))
    }
}

/** L'essai : chaque touche s'allume et reste marquée ; garder B appuyé une seconde le termine. */
@Composable
private fun Trying(pad: Gamepad, form: Form, live: () -> PadLive?, done: () -> Unit) {
    val t = texts()
    fun g(k: String, vararg v: Pair<String, String>) = t.games("controllers.$k", *v)
    val p = LocalCristal.current
    val tv = form == Form.Tv
    var tried by remember(pad.deviceId) { mutableStateOf(emptySet<Int>()) }
    var hold by remember { mutableFloatStateOf(0f) }
    DisposableEffect(Unit) { PadMonitor.trying = true; onDispose { PadMonitor.trying = false } }
    LaunchedEffect(pad.deviceId) { snapshotFlow { live()?.held().orEmpty() intersect KEYS }.collect { tried = tried + it } }
    LaunchedEffect(pad.deviceId) {
        snapshotFlow { Pad.B in live()?.buttons.orEmpty() }.collectLatest { down ->
            hold = 0f
            if (down) { val t0 = withFrameNanos { it }; while (hold < 1f) hold = withFrameNanos { (it - t0) / 1e9f }.coerceAtMost(1f); done() }
        }
    }
    val number = java.text.NumberFormat.getInstance(androidx.compose.ui.platform.LocalConfiguration.current.locales[0]).apply { minimumFractionDigits = 2; maximumFractionDigits = 2 }
    val s = if (tv) 25f else 14.5f
    val stick = @Composable { name: String, x: (PadAxes) -> Int, y: (PadAxes) -> Int, end: Boolean ->
        val a = live()?.axes ?: PadAxes.REST
        Column(horizontalAlignment = if (end) Alignment.End else Alignment.Start) { KText(name, KnStyle.body(s, 560), color = p.textSecond); KText("x ${number.format(x(a) / 32767f)}  y ${number.format(y(a) / 32767f)}", KnStyle.mono(if (tv) s else 13f, tracking = -0.04f), spoken = "") }
    }
    val trigger = @Composable { name: String, v: (PadAxes) -> Int, end: Boolean ->
        Column(Modifier.width(if (tv) 250.dp else 130.dp), horizontalAlignment = if (end) Alignment.End else Alignment.Start) {
            KText(name, KnStyle.body(s, 560), color = p.textSecond)
            Spacer(Modifier.padding(top = if (tv) 12.dp else 7.dp).fillMaxWidth().height(if (tv) 9.dp else 6.dp).drawBehind {
                val w = size.width * v(live()?.axes ?: PadAxes.REST) / 32767f
                drawRoundRect(p.line, cornerRadius = CornerRadius(size.height / 2)); drawRoundRect(p.accent, Offset(if (end) size.width - w else 0f, 0f), Size(w, size.height), CornerRadius(size.height / 2))
            })
        }
    }
    val signs = when (pad.signs) { PadSigns.PLAYSTATION -> Triple("L2", "R2", "○"); PadSigns.XBOX -> Triple("LT", "RT", "B"); PadSigns.NINTENDO -> Triple("ZL", "ZR", "A") }
    val left = @Composable { Column(verticalArrangement = Arrangement.spacedBy(if (tv) 34.dp else 14.dp)) { stick(g("leftStick"), { it.lx }, { it.ly }, false); trigger(signs.first, { it.l2 }, false) } }
    val right = @Composable { Column(verticalArrangement = Arrangement.spacedBy(if (tv) 34.dp else 14.dp), horizontalAlignment = Alignment.End) { stick(g("rightStick"), { it.rx }, { it.ry }, true); trigger(signs.second, { it.r2 }, true) } }
    val foot = @Composable {
        FlowRow(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Arrangement.spacedBy(10.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            KText(if (tried.size >= KEYS.size) g("everythingWorks") else g("ofButtonsTried", "x" to "${tried.size}", "y" to "${KEYS.size}"), KnStyle.body(if (tv) 34f else 18f, 620), Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Spacer(Modifier.size(if (tv) 54.dp else 30.dp).drawBehind { val w = (if (tv) 5 else 3).dp.toPx(); val r = size.minDimension / 2 - w; drawCircle(p.lineStrong, r, style = Stroke(w * 0.8f)); drawArc(p.accent, -90f, 360f * hold, false, Offset(center.x - r, center.y - r), Size(2 * r, 2 * r), style = Stroke(w)) })
                // « Gardez {b} appuyé pour finir » : la touche est dessinée à sa place.
                val (before, after) = g("holdToFinish", "b" to "\u0001").split('\u0001')
                Row(Modifier.semantics(mergeDescendants = true) { contentDescription = before + signs.third + after }, Arrangement.spacedBy(if (tv) 11.dp else 6.dp), Alignment.CenterVertically) {
                    KText(before.trim(), KnStyle.body(if (tv) 28f else 15.5f), color = p.textSecond, spoken = "")
                    Box(Modifier.size(if (tv) 46.dp else 26.dp).drawBehind { drawCircle(p.lineStrong, size.minDimension / 2 - 1.dp.toPx(), style = Stroke(2.dp.toPx())); if (pad.sony) drawCircle(p.text, size.minDimension * 0.19f, style = Stroke(size.minDimension * 0.065f)) }, Alignment.Center) { if (!pad.sony) KText(signs.third, KnStyle.body(if (tv) 23f else 13f, 640, 1f), spoken = "") }
                    KText(after.trim(), KnStyle.body(if (tv) 28f else 15.5f), color = p.textSecond, spoken = "")
                }
            }
        }
    }
    val head = @Composable {
        FlowRow(horizontalArrangement = Arrangement.spacedBy(if (tv) 34.dp else 14.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            KText(pad.name, KnStyle.title(if (tv) 50f else 26f), title = true)
            KText(g("whileTryingTheButtonsNo"), KnStyle.body(if (tv) 28f else 15f), color = p.muted)
        }
    }
    if (tv) Box(Modifier.fillMaxSize().padding(horizontal = 90.dp).padding(top = 64.dp, bottom = 56.dp)) {
        head()
        PadDrawing(pad.signs, live, Modifier.align(Alignment.Center).width(1080.dp)) { tried }
        Box(Modifier.offset(y = 546.dp)) { left() }
        Box(Modifier.align(Alignment.TopEnd).offset(y = 546.dp)) { right() }
        Box(Modifier.align(Alignment.BottomCenter)) { foot() }
    } else Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (form == Form.Phone) 20.dp else 36.dp).padding(top = 8.dp, bottom = 30.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        KButton(t.link("start.common.back"), done, Modifier.align(Alignment.Start).offset(x = (-12).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f)
        Box(Modifier.fillMaxWidth()) { head() }
        if (form == Form.PhoneLand) Row(Modifier.padding(vertical = 10.dp), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) { left(); PadDrawing(pad.signs, live, Modifier.weight(1f)) { tried }; right() }
        else { PadDrawing(pad.signs, live, Modifier.padding(vertical = 20.dp).widthIn(max = 680.dp).fillMaxWidth()) { tried }; Row(Modifier.widthIn(max = 680.dp).fillMaxWidth().padding(bottom = 24.dp), Arrangement.SpaceBetween) { left(); right() } }
        foot()
    }
}
