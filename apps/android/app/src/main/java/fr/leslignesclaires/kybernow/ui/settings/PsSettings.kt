@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package fr.leslignesclaires.kybernow.ui.settings

import android.view.InputDevice
import android.view.KeyEvent
import fr.leslignesclaires.kybernow.model.realKeyboard
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.focusTarget
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEvent as ComposeKeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.KyberNowApp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.PsNative
import fr.leslignesclaires.kybernow.playstation.PsAccount
import fr.leslignesclaires.kybernow.playstation.PsConsole
import fr.leslignesclaires.kybernow.playstation.PsKeys
import fr.leslignesclaires.kybernow.model.Upscaling
import fr.leslignesclaires.kybernow.playstation.PsStatus
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dialog
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.Form
import fr.leslignesclaires.kybernow.ui.cristal.JourneyAct
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.Tinted
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.gamepads.PadDrawing
import fr.leslignesclaires.kybernow.ui.gamepads.PadSigns
import fr.leslignesclaires.kybernow.ui.playstation.PsHdr
import fr.leslignesclaires.kybernow.ui.playstation.accountName
import fr.leslignesclaires.kybernow.ui.playstation.psStatusLabel
import java.text.NumberFormat
import kotlin.math.abs
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

/** Les actions de la manette, rangées comme sur la page : leur nom dans le cœur (`Action::ALL`), leur nom à l'écran. */
private val ACTIONS = listOf(
    listOf("left_stick_up" to "leftStickUp", "left_stick_down" to "leftStickDown", "left_stick_left" to "leftStickLeft", "left_stick_right" to "leftStickRight", "l3" to "l3"),
    listOf("cross" to "cross", "circle" to "circle", "square" to "square", "triangle" to "triangle", "l1" to "l1", "r1" to "r1"),
    listOf("l2" to "l2", "r2" to "r2"),
    listOf("dpad_up" to "up", "dpad_down" to "down", "dpad_left" to "left", "dpad_right" to "right"),
    listOf("options" to "options", "create" to "create", "ps" to "psButton", "touchpad" to "touchpad"),
    listOf("right_stick_up" to "", "right_stick_down" to "", "right_stick_left" to "", "right_stick_right" to "", "r3" to "r3"),
)
private val RIGHT_STICK = mapOf(
    "right_stick_up" to R.string.ps_action_right_stick_up, "right_stick_down" to R.string.ps_action_right_stick_down, "right_stick_left" to R.string.ps_action_right_stick_left, "right_stick_right" to R.string.ps_action_right_stick_right,
)

/** Une entrée de la disposition : `{"key": usage}` ou `{"mouse": bouton}`. */
private data class PsInput(val key: Int?, val mouse: Int?) {
    fun json(): JSONObject = if (key != null) JSONObject().put("key", key) else JSONObject().put("mouse", mouse)

    companion object {
        fun parse(o: JSONObject) = PsInput(if (o.has("key")) o.getInt("key") else null, if (o.has("mouse")) o.getInt("mouse") else null)
    }
}

@Composable
private fun inputLabel(i: PsInput): String = when {
    i.key != null -> PsKeys.label(i.key, stringResource(R.string.ps_input_space))
    i.mouse == 0 -> stringResource(R.string.ps_input_left_click)
    i.mouse == 1 -> stringResource(R.string.ps_input_right_click)
    i.mouse == 2 -> stringResource(R.string.ps_input_middle_click)
    i.mouse == 3 -> stringResource(R.string.ps_input_button4)
    else -> stringResource(R.string.ps_input_button5)
}

/**
 * « Réglages de {nom} » d'une console (docs/link-ui.md, « Réglages de la console ») : la page de réglages commune, à la
 * teinte des consoles. Image, Clavier et souris, Manette, Console. Sur Android, une partie est toujours en plein écran.
 */
@Composable
fun ConsoleSettingsScreen(consoleId: String, onBack: () -> Unit, onRemoved: () -> Unit, tryPad: () -> Unit = {}, pairOther: (PsConsole) -> Unit = {}) {
    val ps = KyberNowApp.instance.ps
    val consoles by ps.store.consoles.collectAsState()
    val pairings by ps.store.pairings.collectAsState()
    // L'état suit les recherches sur le réseau.
    val found by ps.found.collectAsState()
    DisposableEffect(Unit) { ps.start(); onDispose { ps.stop() } }
    val c = consoles.firstOrNull { it.id == consoleId } ?: return
    val context = androidx.compose.ui.platform.LocalContext.current
    val accounts = remember(c, pairings) { ps.store.pairedAccounts(c) }
    ConsoleSettingsContent(
        c, remember(found, c) { ps.status(c) }, accounts, { f -> ps.store.update(c.id, f) }, onBack, { ps.store.remove(c); onRemoved() }, tryPad,
        if (ps.store.unpairedAccounts(c.hostId).isNotEmpty() || accounts.isEmpty()) ({ pairOther(c) }) else null,
        screen = remember { fr.leslignesclaires.kybernow.model.Screen.of(context).current.let { it.width to it.height } },
        hdr = remember(c) { c.hdr && c.ps5 && PsHdr.screen(context) && PsHdr.decoder && JSONObject(c.settings ?: "{}").optString("codec") != "h264" },
    )
}

/** Les mêmes, sans l'app (essais, vitrine). [start] : la rubrique ouverte ; [screen] : les pixels de cet écran ; [hdr] : la partie sera en HDR. */
@Composable
fun ConsoleSettingsContent(
    c: PsConsole, status: PsStatus?, accounts: List<PsAccount>, update: ((PsConsole) -> PsConsole) -> Unit, onBack: () -> Unit, remove: () -> Unit, tryPad: () -> Unit, pairOther: (() -> Unit)?, start: String? = null,
    screen: Pair<Int, Int>? = null, hdr: Boolean = false,
) {
    val t = texts()
    fun g(k: String, vararg v: Pair<String, String>) = t.games("settings.$k", *v)
    val tv = LocalTv.current
    val settings = remember(c.settings) { JSONObject(c.settings ?: PsNative.defaultSettings()) }
    val layout = remember(c.layout) { JSONObject(c.layout ?: PsNative.defaultLayout()) }
    fun save(f: (JSONObject) -> Unit) { val o = JSONObject(settings.toString()).also(f); update { it.copy(settings = o.toString()) } }
    fun arrange(f: (JSONObject) -> Unit) { val o = JSONObject(layout.toString()).also(f); update { it.copy(layout = o.toString()) } }
    val bindings = remember(layout) { val a = layout.optJSONArray("bindings") ?: JSONArray(); List(a.length()) { a.getJSONArray(it).let { p -> PsInput.parse(p.getJSONObject(0)) to p.getString(1) } } }
    fun bind(list: List<Pair<PsInput, String>>) = arrange { o -> o.put("bindings", JSONArray().apply { list.forEach { (i, a) -> put(JSONArray().put(i.json()).put(a)) } }) }
    var editing by remember { mutableStateOf<Pair<String, PsInput?>?>(null) }
    var removing by remember { mutableStateOf(false) }

    val drawing: @Composable () -> Unit = { Box(Modifier.fillMaxSize(), Alignment.Center) { PadDrawing(PadSigns.PLAYSTATION, { null }, Modifier.width(820.dp)) } }

    // Image
    val sizes = listOf("auto" to g("auto"), "p1080" to "1080p", "p720" to "720p", "p540" to "540p", "p360" to "360p")
    val size = settings.optString("resolution", "auto")
    val rates = listOf(60, 30)
    val kbps = settings.takeIf { !it.isNull("bitrate_kbps") && it.has("bitrate_kbps") }?.optInt("bitrate_kbps")
    val codecs = listOf("auto" to g("auto"), "h264" to "H.264", "h265" to "H.265")
    val codec = settings.optString("codec", "auto")
    val sent = when (size) { "p720" -> 1280 to 720; "p540" -> 960 to 540; "p360" -> 640 to 360; else -> 1920 to 1080 }
    val enlarge = screen?.let { to ->
        upscaling("ps.", g("upscaleThePictureToThe"), "", g("sharpness"), "", c.id, c.upscale, Upscaling.CONSOLE, c.sharpness, sent, to, hdr,
            { on -> save { it.put("upscale", on).put("upscale_chosen", true) } }, { n -> save { it.put("sharpness", n) } })
    }.orEmpty()
    val picture = Section("console.image", Icons.ecran, g("picture"), g("theConsoleSends1080pAt"), Side.APP, listOf(SettingGroup(null, listOf(
        Setting("ps.definition", g("resolution"), g(if (size == "auto" || size == "p1080") "theHighestTheConsoleAccepts" else "lessDetailButLessBitrate"), Control.Choice(sizes.map { Option(it.second) }, sizes.indexOfFirst { it.first == size }) { i -> save { it.put("resolution", sizes[i].first) } }),
        Setting("ps.images", g("framesPerSecond"), "", Control.Choice(rates.map { Option(g("fps", "x" to "$it")) }, rates.indexOf(settings.optInt("fps", 60))) { i -> save { it.put("fps", rates[i]) } }),
        Setting("ps.debit", g("bitrate"), g(if (kbps == null) "followsTheResolution" else "setByHand"), Control.Choice(listOf(Option(g("auto")), Option(g("mbitS", "x" to "${(kbps ?: 15_000) / 1000}"))), if (kbps == null) 0 else 1) { i -> save { it.put("bitrate_kbps", if (i == 0) JSONObject.NULL else kbps ?: 15_000) } }),
    ) + listOfNotNull(
        kbps?.let { Setting("ps.debit.valeur", "", "", Control.Level(it / 1000, 2, 100, 1, "Mbit/s") { v -> save { o -> o.put("bitrate_kbps", v * 1000) } }) },
        if (c.ps5) Setting("ps.format", g("videoFormat"), g(when (codec) { "h264" -> "noHdr"; "h265" -> "sharperThanH264At"; else -> "h265IfThisDevice" }), Control.Choice(codecs.map { Option(it.second) }, codecs.indexOfFirst { it.first == codec }) { i -> save { it.put("codec", codecs[i].first) } })
        else Setting("ps.format", g("videoFormat"), g("thePs4OnlySendsH"), Control.Fact("H.264", mono = true)),
        Setting("ps.garder", t.settings("setting.garder.label"), stringResource(R.string.ps_keep_picture_help), Control.Switch(c.keepPicture) { on -> update { it.copy(keepPicture = on) } }),
    ) + enlarge)), card = { TvFacts(g("picture"), listOf(g("resolution") to sizes.first { it.first == size }.second, g("framesPerSecond") to g("fps", "x" to "${settings.optInt("fps", 60)}"), g("bitrate") to if (kbps == null) g("auto") else g("mbitS", "x" to "${kbps / 1000}"))) })

    // Clavier et souris
    val said = bindings.groupBy({ it.second }, { it.first })
    fun row(action: String, name: String, words: List<String>) = Setting("ps.$action", name, "", if (tv) Control.Button(words.joinToString(", ").ifEmpty { g("none") }) { editing = action to null } else Control.Own(words.joinToString(", ")) { Keys(name, said[action].orEmpty(), words) { editing = action to it } })
    val keys = ACTIONS.mapIndexed { i, group ->
        SettingGroup(t.games("keyGroup.$i"), group.map { (action, key) -> row(action, RIGHT_STICK[action]?.let { stringResource(it) } ?: t.games("consoleButton.$key"), said[action].orEmpty().map { inputLabel(it) }) })
    }
    val stick = layout.optBoolean("mouse_stick", true)
    val curves = listOf(1.2, 1.0, 0.8)
    val number = NumberFormat.getInstance(LocalConfiguration.current.locales[0]).apply { minimumFractionDigits = 1; maximumFractionDigits = 1 }
    val percent = if (t.french) "\u00a0%" else "%"
    val mouse = SettingGroup(g("mouse"), listOf(Setting("ps.souris", g("theMouseHoldsTheRight"), g("toAimAndTurnThe"), Control.Switch(stick) { v -> arrange { it.put("mouse_stick", v) } })) + if (!stick) emptyList() else listOf(
        Setting("ps.sensibilite", g("sensitivity"), "", Control.Level((layout.optDouble("sensitivity", 1.0) * 10).roundToInt(), 2, 50, 1, "", say = { number.format(it / 10.0) }) { v -> arrange { it.put("sensitivity", v / 10.0) } }),
        Setting("ps.reactivite", g("startingResponse"), "", Control.Choice((0..2).map { Option(g("react.$it")) }, curves.indices.minByOrNull { abs(curves[it] - layout.optDouble("curve", 0.8)) }!!) { i -> arrange { it.put("curve", curves[i]) } }),
        Setting("ps.inclinaison", g("minimumTilt"), g("toGetPastGamesDead"), Control.Level((layout.optDouble("deadzone", 0.2) * 100).roundToInt(), 0, 50, 5, percent) { v -> arrange { it.put("deadzone", v / 100.0) } }),
        Setting("ps.inverser", g("invertVerticalAxis"), "", Control.Switch(layout.optBoolean("invert_y", false)) { v -> arrange { it.put("invert_y", v) } }),
    ))
    val back = SettingGroup(null, listOf(Setting("ps.defaut", g("defaultLayout"), "", Control.Button(g("defaultLayout")) { update { it.copy(layout = null) } })))
    val commands = Section("console.commandes", Icons.clavier2, g("keyboardAndMouse"), g("theKeyboardAndMouseStand"), Side.APP, keys + mouse + back, card = drawing)

    // Manette
    fun strength(id: String, name: String, key: String) = Setting(id, name, "", Control.Level(settings.optInt(key, 100), 0, 100, 10, percent) { v -> save { it.put(key, v) } })
    val pad = Section("console.manette", Icons.pad, g("controller"), g("forTheDualsenseHdHaptics"), Side.APP, listOf(SettingGroup(null, listOf(
        strength("ps.vibrations", g("rumble"), "rumble"), Setting("ps.gachettes", g("adaptiveTriggers"), stringResource(R.string.ps_android_triggers), strength("", "", "triggers").control), Setting("ps.essai", g("tryTheController"), "", Control.Button(g("tryTheController"), go = tryPad)),
    ))), lead = if (tv) null else ({ PadDrawing(PadSigns.PLAYSTATION, { null }, Modifier.widthIn(max = 430.dp).fillMaxWidth().padding(bottom = 14.dp)) }), card = drawing)

    // Console
    val console = Section("console.console", Icons.reglages, g("console"), "", Side.APP, listOf(
        SettingGroup(g("pairedAccounts"), accounts.map { Setting("ps.compte.${it.id}", accountName(it), "", Control.Fact("")) } + listOfNotNull(pairOther?.let { Setting("ps.associer", g("pairWithAnotherAccount"), "", Control.Button(t.games("common.pair"), go = it)) })),
        SettingGroup(null, listOf(Setting("ps.retirer", g("removeThisConsole"), g("youCanPairItAgain"), Control.Button(t.games("accounts.remove")) { removing = true }))),
    ), card = { TvFacts(c.name, listOf(g("console") to if (c.ps5) "PS5" else "PS4", g("pairedAccounts") to accounts.map { accountName(it) }.joinToString(", "))) })

    val on = status == PsStatus.ON
    val subject = Subject(c.name, listOfNotNull(if (c.ps5) "PS5" else "PS4", status?.let { psStatusLabel(it) }).joinToString(" · "), when (status) { PsStatus.ON, PsStatus.AWAY -> Dot.On; PsStatus.STANDBY -> Dot.Waiting; else -> Dot.Off }, KnTokens.Tint.Rubis, on, null, what = t.games("common.consoleSettings"))
    Tinted(LocalCristal.current.with(KnTokens.Tint.Rubis)) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val form = Form.of(maxWidth, maxHeight, tv)
            val low = WindowInsets.safeDrawing.asPaddingValues().calculateBottomPadding()
            val sections = listOf(picture, commands, pad, console)
            if (tv) TvSettings(subject, sections, onBack, start = start?.let { it to "" }) else SettingsView(subject, sections, onBack, start)
            Dialog(removing, g("removeFromThisDevice", "n" to c.name), { removing = false }, form, lead = g("youCanPairItAgain"), bottom = low, acts = listOf(JourneyAct(t.games("accounts.remove"), Kind.Outline) { removing = false; remove() }, JourneyAct(t.games("common.cancel"), first = true) { removing = false }))
            // Une touche à donner : la prochaine frappe, ou un bouton de la souris.
            val (action, old) = editing ?: ("" to null)
            val give = { input: PsInput ->
                // Une touche déjà prise ailleurs change de place.
                bind(bindings.filterNot { it.first == input || (old != null && it.first == old && it.second == action) } + (input to action))
                editing = null
            }
            val drop = { if (old != null) bind(bindings.filterNot { it.first == old && it.second == action }); editing = null }
            Dialog(editing != null, g("pressAKeyOrClick"), { editing = null }, form, lead = g("escCancelsBackspaceRemovesThe"), bottom = low, acts = listOfNotNull(if (old != null) JourneyAct(t.games("accounts.remove"), go = drop) else null, JourneyAct(t.games("common.cancel")) { editing = null })) {
                val focus = remember { FocusRequester() }
                LaunchedEffect(editing != null) { if (editing != null) runCatching { focus.requestFocus() } }
                FlowRow(Modifier.focusRequester(focus).onPreviewKeyEvent { e -> pressed(e, give, drop) { editing = null } }.focusTarget(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
                    if (!tv) (0..2).forEach { b -> val i = PsInput(null, b); KButton(inputLabel(i), { give(i) }, scale = Scale.Small) }
                }
            }
        }
    }
}

/** La frappe attendue : Échap annule, Effacement retire, une touche connue est donnée. */
private fun pressed(e: ComposeKeyEvent, give: (PsInput) -> Unit, drop: () -> Unit, cancel: () -> Unit): Boolean {
    if (e.type != KeyEventType.KeyDown) return true
    when (e.nativeKeyEvent.keyCode) {
        KeyEvent.KEYCODE_ESCAPE, KeyEvent.KEYCODE_BACK -> cancel()
        KeyEvent.KEYCODE_DEL -> drop()
        // La télécommande et la manette vont aux boutons de la fenêtre.
        KeyEvent.KEYCODE_DPAD_CENTER -> return false
        KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_RIGHT -> if (!typed(e.nativeKeyEvent)) return false else PsKeys.usage(e.nativeKeyEvent).takeIf { it >= 0 }?.let { give(PsInput(it, null)) }
        else -> PsKeys.usage(e.nativeKeyEvent).takeIf { it >= 0 }?.let { give(PsInput(it, null)) }
    }
    return true
}

/** Une flèche tapée sur un vrai clavier : elle se donne. Celle d'une télécommande ou d'une manette déplace le focus. */
private fun typed(e: KeyEvent): Boolean =
    !e.isFromSource(InputDevice.SOURCE_GAMEPAD) && !e.isFromSource(InputDevice.SOURCE_JOYSTICK) && realKeyboard(e.device)

/** Les touches d'une action, chacune se change ; « + » en ajoute une. */
@Composable
private fun Keys(name: String, inputs: List<PsInput>, words: List<String>, edit: (PsInput?) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    FlowRow(horizontalArrangement = Arrangement.spacedBy(5.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
        inputs.forEachIndexed { i, k -> Pressable({ edit(k) }, label = t.games("settings.change", "x" to name, "t" to words[i]), focus = FocusLook(8.dp)) { s -> Cap(words[i], if (s.hover || s.pressed) p.accent else p.lineStrong) } }
        Pressable({ edit(null) }, label = t.games("settings.addAKey", "x" to name), focus = FocusLook(8.dp)) { Box(Modifier.size(44.dp), Alignment.Center) { Picto(Icons.plus, 19.dp, color = p.muted) } }
    }
}

@Composable
private fun Cap(word: String, line: Color) {
    val p = LocalCristal.current
    Box(Modifier.heightIn(min = 44.dp).widthIn(min = 44.dp).ground(p.surface, CutShape(8.dp), line).padding(horizontal = 12.dp), Alignment.Center) { KText(word, KnStyle.body(14.5f, 600), maxLines = 1, spoken = "") }
}
