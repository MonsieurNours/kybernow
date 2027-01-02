package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.ShareRole
import fr.leslignesclaires.kybernow.session.Capsule
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.lendTimeText
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.Page
import fr.leslignesclaires.kybernow.ui.cristal.Surface45
import fr.leslignesclaires.kybernow.ui.cristal.arrives
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.pageItem
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.roundToInt

// Ce que disent les groupes

private class Link(val word: String, val color: Color, val value: String)

@Composable
private fun link(ui: SessionUi): Link {
    val t = texts()
    val p = LocalCristal.current
    val sec by ui.state.second.collectAsState()
    val strained by ui.state.strained.collectAsState()
    // Faible : le débit est tombé sous les deux tiers de celui voulu.
    val weak = strained || sec?.target?.let { it.bitrate > 0 && it.bitrate * 3 < it.profile * 2 } == true
    val c by ui.state.capsule.collectAsState()
    val ms = sec?.latencyMs?.let { t.session("common.ms", "n" to String.format(LocalConfiguration.current.locales[0], "%.1f", it)) }.orEmpty()
    return when {
        c is Capsule.Reconnecting -> Link(t.session("state.reconnecting"), p.bad, "")
        weak -> Link(t.session("state.weakNetwork"), p.warn, ms)
        else -> Link(t.session("state.smooth"), p.ok, ms)
    }
}

@Composable
private fun under(ui: SessionUi): String {
    val t = texts()
    val route by ui.state.route.collectAsState()
    val role by ui.state.shareRole.collectAsState()
    return when {
        ui.borrower -> lendTimeText(ui)
        ui.guest -> t.session("role." + when (role) { ShareRole.SPECTATOR -> "spectator"; ShareRole.PLAYER -> "player"; ShareRole.KBM -> "keyboardAndMouse"; ShareRole.PLAYER_KBM -> "playerKeyboardAndMouse" }) + (if (route?.viaRelay == true) " · " + t.session("common.viaTheRelay") else "")
        route == null -> ""
        route?.viaRelay == true && route?.transport != fr.leslignesclaires.kybernow.core.RouteTransport.DIRECT_AWAY -> t.session("common.viaTheRelay")
        else -> t.session("common.directConnection")
    }
}

@Composable
private fun boardName(ui: SessionUi) = when {
    ui.borrower -> texts().session("borrower.lentBy", "n" to ui.lender)
    else -> ui.hostName
}

@Composable
private fun pictureState(ui: SessionUi): String {
    val t = texts()
    val q by ui.state.shareQuality.collectAsState()
    val image by ui.state.shareImage.collectAsState()
    // Chez un invité : ce qu'il reçoit, sinon ce qu'il a demandé.
    if (ui.guest) return image?.label ?: fr.leslignesclaires.kybernow.ui.share.qualityLabel(q)
    return listOfNotNull(ui.settings?.let { t.session(if (it.custom) "profile.custom" else "profile." + profileKey(ui.profile)) }, received(ui).ifEmpty { null }).joinToString(" · ")
}

@Composable
private fun soundState(ui: SessionUi): String {
    val t = texts()
    val a by ui.state.audioOutput.collectAsState()
    if (ui.console?.muted == true || ui.silent) return t.session("common.soundOff")
    return when (a?.first) { null -> ""; 6 -> "5.1"; 8 -> "7.1"; else -> t.session("channels.stereo") }
}

@Composable
private fun controlsState(ui: SessionUi): String {
    val t = texts()
    val pads by ui.state.pads.collectAsState()
    val n = pads.count { !it.onScreen }
    return when {
        !ui.tv && ui.console == null -> t.session(if (ui.directTouch) "touch.directTouch" else "touch.touchpad")
        n == 1 -> pads.first { !it.onScreen }.name
        n > 1 -> t.session("manettes.controllers", "n" to "$n")
        else -> ""
    }
}

/** Ce que « Partager » a en cours : des demandes d'abord, puis les invités, sinon le code. */
@Composable
private fun shareState(ui: SessionUi): Pair<String, Boolean> {
    val t = texts()
    val share by ui.state.share.collectAsState()
    val lend by ui.state.lend.collectAsState()
    val s = share
    val asks = (s?.requests?.size ?: 0) + (lend?.requests?.size ?: 0)
    return when {
        asks > 0 -> pluralStringResource(R.plurals.share_requests, asks, asks) to true
        s != null && s.guests.isNotEmpty() -> (if (s.guests.size == 1) t.session("count.n1Guest") else t.session("count.guests", "n" to "${s.guests.size}")) to true
        s != null -> s.codeText to true
        else -> t.session("sharePages.withACode") to false
    }
}

/** Les groupes que cette session montre, dans l'ordre. */
@Composable
private fun groups(ui: SessionUi): List<Panel> {
    val role by ui.state.shareRole.collectAsState()
    return buildList {
        // Un ami n'a que le HDR et la définition à remettre ; sans l'un ni l'autre, rien à ouvrir.
        val offer by ui.state.restoreOffer.collectAsState()
        if (ui.console == null && (ui.guest || ui.settings != null || ui.hdrState.shown || offer != null)) add(Panel.PICTURE)
        add(Panel.SOUND)
        if (!ui.guest || role.keyboardMouse || role.pads) add(Panel.CONTROLS)
        if (!ui.guest && !ui.borrower && ui.console == null) add(Panel.SHARE)
    }
}

private fun sign(p: Panel) = when (p) { Panel.PICTURE -> Signs.image; Panel.SOUND -> Signs.sound; Panel.CONTROLS -> Signs.controls; Panel.SHARE -> Signs.share; Panel.STATS -> Signs.pulse; Panel.COMPUTER -> Icons.laptop }
private fun groupKey(p: Panel) = "group." + when (p) { Panel.PICTURE -> "picture"; Panel.SOUND -> "sound"; Panel.CONTROLS -> "controls"; Panel.SHARE -> "share"; Panel.STATS -> "statistics"; Panel.COMPUTER -> "computer" }

@Composable
private fun title(ui: SessionUi, p: Panel): String {
    val t = texts()
    return when (p) {
        Panel.COMPUTER -> ui.computerName
        Panel.STATS -> t.session("statistics.statistics")
        Panel.PICTURE -> t.session("panel.pictureAndQuality")
        Panel.SOUND -> t.session(if (ui.micShown) "panel.soundMicrophoneAndCamera" else "panel.soundAndCamera")
        Panel.CONTROLS -> t.session("group.controls")
        Panel.SHARE -> when (ui.shareTab) { 1 -> t.session("lend.lend", "n" to ui.computerName); 2 -> t.session("recording.recordTheSession"); else -> t.session("share.share", "n" to ui.computerName) }
    }
}

@Composable
private fun PanelBody(ui: SessionUi, p: Panel) = when (p) {
    Panel.COMPUTER -> ComputerPanel(ui)
    Panel.STATS -> if (ui.console != null) fr.leslignesclaires.kybernow.session.ConsoleStatsLines(ui.console) else StatsPane(ui)
    Panel.PICTURE -> PicturePanel(ui)
    Panel.SOUND -> SoundPanel(ui)
    Panel.CONTROLS -> ControlsPanel(ui)
    Panel.SHARE -> SharingPanel(ui)
}

/** Le panneau de l'ordinateur a quelque chose à montrer : ses écrans, à son propriétaire ou à qui regarde avec son compte. */
@Composable
internal fun hasComputer(ui: SessionUi): Boolean {
    val displays by ui.state.displays.collectAsState()
    return ui.console == null && !ui.borrower && if (ui.guest) ui.watch?.screens?.isNotEmpty() == true else displays.isNotEmpty() || Available.handoff || ui.others.isNotEmpty()
}

// Au toucher : le tiroir

/**
 * Le tiroir d'un téléphone et d'une tablette : à droite, ou en bas d'un téléphone debout. Un panneau y prend toute la
 * place, « Retour » revient aux groupes. Toucher à côté, ou glisser vers la droite, le ferme.
 */
@Composable
fun Drawer(ui: SessionUi, handle: () -> Rect? = { null }, hidden: Boolean = false) = CompositionLocalProvider(LocalEm provides 16f) {
    val t = texts()
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth >= 1000.dp
        val sheet = maxWidth <= 600.dp
        val low = maxHeight < 480.dp
        if (ui.barOpen) Box(Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { ui.barOpen = false } })
        val place = when {
            sheet -> Modifier.align(Alignment.BottomCenter).fillMaxWidth().heightIn(max = maxHeight * 0.76f)
            wide -> Modifier.align(Alignment.CenterEnd).width(416.dp).heightIn(max = maxHeight - 40.dp)
            else -> Modifier.align(Alignment.CenterEnd).fillMaxHeight().width(384.dp)
        }
        Surface45(ui.barOpen && !hidden, place, handle, CutShape(0.dp, 26.dp, top = true)) {
            val label = t.session("common.sessionBar")
            Box(
                Modifier.ground(Glass.pane, CutShape(0.dp, 26.dp, top = true), Glass.line).edge(26.dp).semantics { paneTitle = label }
                    .windowInsetsPadding(WindowInsets.displayCutout)
                    .pointerInput(sheet) { if (!sheet) { var d = 0f; detectHorizontalDragGestures({ d = 0f }, { if (d > 90 * density) ui.barOpen = false }) { _, x -> d += x } } },
            ) {
                CompositionLocalProvider(LocalLow provides (low && ui.panel == Panel.PICTURE)) { Page(ui.panel ?: MAIN, back = ui.panel == null) { p -> if (p is Panel) DrawerPanel(ui, p, wide || sheet) else DrawerMain(ui, wide, wide || sheet) } }
            }
        }
    }
}
private val MAIN = Any()

@Composable
private fun Close(ui: SessionUi) = Command({ ui.barOpen = false }, Modifier.size(44.dp), 8.dp, label = texts().session("common.close")) { Box(contentAlignment = Alignment.Center) { Sign(Icons.non, 1.34f, Glass.second) } }

@Composable
private fun DrawerMain(ui: SessionUi, wide: Boolean, loose: Boolean) {
    val t = texts()
    val role by ui.state.shareRole.collectAsState()
    val l = link(ui)
    Column(if (loose) Modifier.fillMaxWidth() else Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().drawBehind { drawRect(Glass.light); drawRect(Glass.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(9.6.dp, 5.6.dp, 4.8.dp, 6.6.dp), verticalAlignment = Alignment.CenterVertically) {
            Command({ ui.panel = Panel.COMPUTER }, Modifier.weight(1f), 0.dp, enabled = hasComputer(ui)) {
                Row(Modifier.fillMaxWidth().heightIn(min = if (wide) 60.dp else 52.dp).padding(horizontal = 0.6f.em), Arrangement.spacedBy(0.62f.em), Alignment.CenterVertically) { Mark(28.dp); Two(boardName(ui), under(ui), names = true) }
            }
            if (ui.console == null || ui.console.stats != null) Command({ ui.panel = Panel.STATS }, label = t.session("group.statistics") + ", " + l.word) {
                Row(Modifier.heightIn(min = 52.dp).padding(horizontal = 0.6f.em), Arrangement.spacedBy(0.62f.em), Alignment.CenterVertically) { Spacer(Modifier.size(0.62f.em).ground(l.color, CutShape(2.dp))); Two(l.word, l.value, mono = true) }
            }
            Close(ui)
        }
        // Partir reste toujours à l'écran : sur un écran bas, ce sont les commandes du milieu qui défilent.
        Column(Modifier.weight(1f, fill = !loose).verticalScroll(rememberScrollState())) {
        val keys = ui.console == null && ui.keyboardMouseAllowed()
        val pads = !ui.guest || role.pads
        val camera by ui.state.cameraOffered.collectAsState()
        val cameraOn by ui.state.cameraState.collectAsState()
        if (keys || pads || ui.micShown || camera) Row(Modifier.fillMaxWidth().padding(start = 0.9f.em, end = 0.9f.em, top = 0.7f.em, bottom = 0.2f.em).arrives(), Arrangement.spacedBy(0.4f.em)) {
            if (keys) Quick(Signs.keyboard, t.session("common.keyboard"), ui.keyboardOpen) { ui.actions.openKeyboard(!ui.keyboardOpen) }
            if (pads) Quick(Icons.pad, t.session("common.controller"), ui.padShown) { ui.actions.setOnScreenPad(!ui.padShown) }
            if (ui.micShown) Quick(if (ui.micChoice) Icons.micro else Signs.micOff, t.session("common.microphone"), ui.micChoice) { ui.actions.setMicrophone(!ui.micChoice) }
            if (camera) Quick(if (cameraOn != 0) Signs.camera else Signs.cameraOff, t.session("common.camera"), cameraOn != 0) { ui.actions.toggleCamera() }
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 0.9f.em, vertical = 0.5f.em).arrives(), Arrangement.spacedBy(0.4f.em)) {
            groups(ui).chunked(if (wide) 1 else 2).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(0.4f.em)) {
                    row.forEach { g -> Group(ui, g, Modifier.weight(1f), if (wide) 60.dp else 58.dp) }
                    if (!wide && row.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
        Extra(ui, Modifier.padding(horizontal = 0.9f.em))
        }
        Leave(ui)
    }
}

/** Ce qui n'a de sens que pour une console. */
@Composable
private fun Extra(ui: SessionUi, modifier: Modifier) {
    val c = ui.console ?: return
    Row(modifier.fillMaxWidth()) { Act(texts().session("playstation.restMode"), c.onRestMode, icon = Icons.power) }
}

@Composable
private fun androidx.compose.foundation.layout.RowScope.Quick(icon: String, name: String, on: Boolean, go: () -> Unit) = Command(go, Modifier.weight(1f), 9.dp, if (on) Glass.text else Glass.light, selected = on, role = androidx.compose.ui.semantics.Role.Switch) {
    Column(Modifier.heightIn(min = 62.dp), Arrangement.spacedBy(2.8.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
        Sign(icon, 1.41f, if (on) Glass.ink else Glass.second)
        KText(name, KnStyle.body(14.08f, 560, 1.35f), color = if (on) Glass.ink else Glass.second, maxLines = 1, shaded = false, fit = true)
    }
}

@Composable
private fun state(ui: SessionUi, g: Panel): Pair<String, Boolean> = when (g) { Panel.PICTURE -> pictureState(ui) to false; Panel.SOUND -> soundState(ui) to false; Panel.CONTROLS -> controlsState(ui) to false; else -> shareState(ui) }

@Composable
private fun Group(ui: SessionUi, g: Panel, modifier: Modifier, height: Dp) {
    val (s, live) = state(ui, g)
    Command({ ui.panel = g }, modifier, 9.dp) {
        Row(Modifier.fillMaxWidth().heightIn(min = height).padding(horizontal = 0.8f.em), Arrangement.spacedBy(0.62f.em), Alignment.CenterVertically) { Sign(sign(g)); Two(texts().session(groupKey(g)), s, live = live) }
    }
}

/** Partir, toujours au bout et en rouge ; l'enregistrement en cours à côté. */
@Composable
private fun Leave(ui: SessionUi) {
    val t = texts()
    val rec by ui.state.recording.collectAsState()
    val giveBack = @Composable { m: Modifier ->
        Command({ ui.giveBackConfirm = true }, m, 9.dp, line = Color(0x47E3EDF0)) {
            Row(Modifier.heightIn(min = 50.dp).padding(horizontal = 0.7f.em), Arrangement.spacedBy(0.5f.em, Alignment.CenterHorizontally), Alignment.CenterVertically) { Sign(Icons.lend, 1.42f, Glass.text); KText(t.session("leave.giveBackTheComputer"), KnStyle.body(16f, 620), color = Glass.text, shaded = false) }
        }
    }
    val leave = @Composable { m: Modifier ->
        Command({ ui.leave() }, m, 9.dp, Glass.leaveFill) {
            Row(Modifier.heightIn(min = 50.dp).padding(horizontal = 0.6f.em), Arrangement.spacedBy(0.62f.em, Alignment.CenterHorizontally), Alignment.CenterVertically) { Sign(Signs.leave, 1.42f, Glass.leave); KText(leaveWord(ui), KnStyle.body(16f, 620, 1.35f), color = Glass.leave, shaded = false) }
        }
    }
    val box = Modifier.fillMaxWidth().padding(0.9f.em, 0.2f.em, 0.9f.em, 0.9f.em)
    BoxWithConstraints(box) {
        // Côte à côte ; l'un sous l'autre quand l'un des deux prendrait plus de deux lignes, ou qu'un de ses mots ne tiendrait pas. L'enregistrement en cours prend trop de place pour trois de front.
        val context = androidx.compose.ui.platform.LocalContext.current
        val d = LocalDensity.current
        val stack = ui.borrower && (rec?.active == true || listOf(t.session("leave.giveBackTheComputer") to 1.3f, leaveWord(ui) to 1f).any { (w, k) ->
            val room = (maxWidth.value - 8) * k / 2.3f - 53
            fun wide(s: String) = fr.leslignesclaires.kybernow.ui.cristal.textWidth(context, d, s, KnStyle.body(16f, 620))
            wide(w) > 1.55f * room || w.split(' ').any { wide(it) > room }
        })
        if (stack) Column(verticalArrangement = Arrangement.spacedBy(0.5f.em)) { if (rec?.active == true) Box(Modifier.padding(horizontal = 0.4f.em)) { Recording(ui) }; giveBack(Modifier.fillMaxWidth()); leave(Modifier.fillMaxWidth()) }
        else Row(horizontalArrangement = Arrangement.spacedBy(0.5f.em), verticalAlignment = Alignment.CenterVertically) {
            if (rec?.active == true) Box(Modifier.padding(horizontal = 0.4f.em)) { Recording(ui) }
            if (ui.borrower) giveBack(Modifier.weight(1.3f))
            leave(Modifier.weight(1f))
        }
    }
}

@Composable
private fun leaveWord(ui: SessionUi) = ui.watch?.stop ?: texts().session(if (ui.guest) "leave.leave" else "common.disconnect")

/** « ● 02:14 » : un toucher ouvre l'onglet, ou rien chez un invité. */
@Composable
private fun Recording(ui: SessionUi, modifier: Modifier = Modifier) = Command({ ui.shareTab = 2; ui.panel = Panel.SHARE; if (ui.tv) ui.recenter++ }, modifier, radius = 6.dp, fill = Color(0x2BFF6B6B), enabled = !ui.guest && !ui.borrower, label = texts().session("recording.recording") + " " + recordingTime(ui)) {
    Row(Modifier.heightIn(min = if (LocalTv.current) 70.dp else 44.dp).padding(horizontal = 0.8f.em), Arrangement.spacedBy(0.45f.em), Alignment.CenterVertically) {
        Sign(Signs.dot, 1.2f, LocalCristal.current.bad, filled = true)
        KText(recordingTime(ui), KnStyle.mono(LocalEm.current * 0.84f, tracking = -0.035f), color = ink(Color(0xFFFFB4B4)), spoken = "", shaded = false)
    }
}

@Composable
private fun DrawerPanel(ui: SessionUi, p: Panel, loose: Boolean) {
    val t = texts()
    Column(if (loose) Modifier.fillMaxWidth() else Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().heightIn(min = 56.dp).drawBehind { drawRect(Glass.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(8.dp, 3.2.dp, 6.4.dp, 3.2.dp), Arrangement.spacedBy(0.4f.em), Alignment.CenterVertically) {
            Command({ ui.panel = null }, Modifier.size(44.dp), 8.dp, label = t.session("common.back")) { Box(contentAlignment = Alignment.Center) { Sign(Icons.retour, 1.34f, Glass.second) } }
            Column(Modifier.weight(1f)) {
                KText(title(ui, p), KnStyle(false, 640, 112f, 19.2f, 1.06f), color = Glass.text, maxLines = 2, title = true, shaded = false, fit = true)
                if (p == Panel.PICTURE) KText(receivedLine(ui), KnStyle(false, 450, 84f, 12.8f, 1.3f), Modifier.padding(top = 0.15f.em), Glass.text, maxLines = 1, shaded = false, fit = true)
            }
            Close(ui)
        }
        Scrolled(ui.bottom, Modifier.then(if (loose) Modifier.weight(1f, fill = false) else Modifier.weight(1f))) { Box(Modifier.padding(1.1f.em, (if (p == Panel.PICTURE && LocalLow.current) 0.55f else 0.9f).em, 1.1f.em, 1.4f.em).pageItem(0)) { PanelBody(ui, p) } }
    }
}

/** Ce qui dépasse défile, et s'estompe en bas tant qu'il reste à lire. */
@Composable
private fun Scrolled(bottom: Boolean, modifier: Modifier, content: @Composable () -> Unit) {
    val s = rememberScrollState()
    if (bottom) LaunchedEffect(s.maxValue) { s.scrollTo(s.maxValue) }
    Box(
        modifier.graphicsLayer { compositingStrategy = if (s.maxValue in 1 until Int.MAX_VALUE) CompositingStrategy.Offscreen else CompositingStrategy.Auto }.drawWithContent {
            drawContent()
            if (s.maxValue in 1 until Int.MAX_VALUE) {
                val left = s.maxValue - s.value
                val h = (44.dp.toPx() * (left / (s.maxValue * 0.15f)).coerceIn(0f, 1f))
                if (h > 1f) drawRect(Brush.verticalGradient(listOf(Color.Black, Color.Transparent), size.height - h, size.height), Offset(0f, size.height - h), Size(size.width, h), blendMode = BlendMode.DstIn)
            }
        }.verticalScroll(s),
    ) { content() }
}

// À la télé : la même barre, en bas

/**
 * Le menu d'une télé : l'image reste dégagée, la barre se tient en bas et le panneau du groupe qui a le focus s'ouvre
 * au-dessus de lui. Tout se compte sur 1 920 points.
 */
@Composable
fun TvBoard(ui: SessionUi, covered: Boolean = false) = CompositionLocalProvider(LocalEm provides 26f) {
    val t = texts()
    val resume = remember { FocusRequester() }
    val at = remember { mutableStateMapOf<Panel, Pair<Float, Float>>() }
    val u = LocalDensity.current.density
    val groups = remember { Panel.entries.associateWith { FocusRequester() } }
    val inside = remember { FocusRequester() }
    // Un groupe : la flèche du haut entre dans son panneau.
    fun Modifier.spot(p: Panel) = focusRequester(groups.getValue(p)).focusProperties { up = inside }.onGloballyPositioned { val r = it.boundsInRoot(); at[p] = r.left / u to r.right / u }
    // Une commande sans panneau : elle mène à l'avis affiché, s'il y en a un.
    val plain = Modifier.focusProperties { up = if (ui.noticeAsks) ui.notice else FocusRequester.Cancel }
    // À l'ouverture, « Reprendre » ; un avis peut ouvrir le menu sur un groupe ; sortir d'un panneau rend le focus au sien.
    // Une question posée dessus l'emporte avec elle en partant : le menu resté ouvert le reprend, sinon il irait à l'image et plus
    // aucune touche ne répondrait.
    var under by remember { mutableStateOf(false) }
    var kept by remember { mutableStateOf<Pair<Panel?, Boolean>>(null to false) }
    val touch = androidx.compose.ui.platform.LocalInputModeManager.current
    LaunchedEffect(ui.menuOpen, ui.recenter, covered) {
        if (covered) { if (!under) kept = ui.panel to ui.inside; under = true; return@LaunchedEffect }
        // Là où l'on était : en perdant la question, le focus a pu passer par une autre commande, qui a ouvert son panneau.
        if (under) { under = false; withFrameNanos { }; if (ui.menuOpen) { ui.panel = kept.first; ui.inside = kept.second } }
        // Un toucher ou un clic (télécommande à pointeur) met Android en mode toucher : rien n'y prend le focus, et les flèches n'entraient pas.
        if (ui.menuOpen) touch.requestInputMode(androidx.compose.ui.input.InputMode.Keyboard)
        if (ui.menuOpen && ui.inside) runCatching { inside.requestFocus() } else if (ui.menuOpen) runCatching { (ui.panel?.let { groups.getValue(it) } ?: resume).requestFocus() } }
    // La commande visée s'en est allée (une demande partie, annulée, un écran retiré) et le focus avec elle, vers la barre ou vers
    // l'image, où plus aucune touche ne répondrait : il revient dans le panneau.
    var lost by remember { mutableIntStateOf(0) }
    val asks by androidx.compose.runtime.rememberUpdatedState(covered)
    LaunchedEffect(lost) {
        if (lost == 0) return@LaunchedEffect
        repeat(2) { withFrameNanos { } }
        val p = ui.panel
        if (p == null || ui.inPanel || !ui.menuOpen || asks || ui.shortcutsOpen) return@LaunchedEffect
        if (runCatching { inside.requestFocus() }.getOrDefault(false) != true) runCatching { groups.getValue(p).requestFocus() }
    }
    Box(Modifier.fillMaxSize()) {
        TvPanel(ui, at, inside, groups) { lost++ }
        val l = link(ui)
        val shape = CutShape(14.dp, 30.dp)
        Surface45(ui.menuOpen, Modifier.align(Alignment.BottomCenter).padding(start = 64.dp, end = 64.dp, bottom = 92.dp).fillMaxWidth(), shape = shape) {
            val label = t.session("common.sessionBar")
            Row(Modifier.fillMaxWidth().heightIn(min = 142.dp).ground(Glass.pane, shape, Glass.line).clip(shape).focusGroup().semantics { paneTitle = label }) {
                Row(Modifier.drawBehind { drawRect(Glass.light) }.padding(vertical = 10.dp)) {
                    if (hasComputer(ui)) Command({ runCatching { inside.requestFocus() } }, Modifier.padding(start = 10.dp).spot(Panel.COMPUTER), 12.dp, if (ui.panel == Panel.COMPUTER) Glass.middle else Color.Transparent, onFocus = { if (it) ui.panel = Panel.COMPUTER }) { Computer(ui) }
                    else Box(Modifier.padding(start = 10.dp)) { Computer(ui) }
                    Command({ runCatching { inside.requestFocus() } }, Modifier.spot(Panel.STATS), 12.dp, if (ui.panel == Panel.STATS) Glass.middle else Color.Transparent, label = t.session("group.statistics") + ", " + l.word, onFocus = { if (it) ui.panel = Panel.STATS }) {
                        Row(Modifier.heightIn(min = 122.dp).padding(horizontal = 0.8f.em), Arrangement.spacedBy(0.62f.em), Alignment.CenterVertically) { Spacer(Modifier.size(0.7f.em).ground(l.color, CutShape(2.dp))); Two(l.word, l.value, Modifier.widthIn(min = 4.3f.em), mono = true) }
                    }
                }
                val beam = LocalCristal.current.beam
                val sheath = LocalCristal.current.accent
                Spacer(Modifier.size(142.dp).drawBehind {
                    val path = androidx.compose.ui.graphics.Path().apply { lineTo(size.width, 0f); lineTo(0f, size.height); close() }
                    drawPath(path, Glass.light)
                    // La lueur de la coupe, douce des deux côtés.
                    val m = center
                    val d = Offset(6.dp.toPx(), 6.dp.toPx())
                    drawLine(androidx.compose.ui.graphics.Brush.linearGradient(*glow.map { (at, a) -> at to sheath.copy(alpha = a) }.toTypedArray(), start = m - d, end = m + d), Offset(0f, size.height), Offset(size.width, 0f), 17.dp.toPx())
                    drawLine(beam, Offset(0f, size.height), Offset(size.width, 0f), 2.dp.toPx())
                })
                val recorded = ui.state.recording.collectAsState().value?.active == true
                var slim by remember(recorded, ui.borrower, groups(ui).size) { mutableStateOf(false) }
                androidx.compose.runtime.CompositionLocalProvider(LocalSlim provides slim) { Shared(Modifier.weight(1f).layout { m, c -> val d = 34.dp.roundToPx(); val q = m.measure(c.copy(minWidth = c.maxWidth + d - 18.dp.roundToPx(), maxWidth = c.maxWidth + d - 18.dp.roundToPx())); layout(c.maxWidth, q.height) { q.place(-d, 0) } }.padding(vertical = 10.dp), slim, { slim = true }) {
                    TvGroup(Icons.lire, t.session("common.resume"), "", plain.focusRequester(resume), onFocus = { if (it) ui.panel = null }) { ui.actions.resume() }
                    for (g in groups(ui)) {
                        val (s, live) = state(ui, g)
                        TvGroup(sign(g), t.session(groupKey(g)), s, Modifier.spot(g), open = ui.panel == g, live = live, onFocus = { if (it) ui.panel = g }) { runCatching { inside.requestFocus() } }
                    }
                    ui.console?.let { c -> TvGroup(Icons.power, t.session("playstation.restMode"), "", plain, onFocus = { if (it) ui.panel = null }) { c.onRestMode() } }
                    val rec by ui.state.recording.collectAsState()
                    if (rec?.active == true) Recording(ui, plain.then(Own))
                    if (ui.borrower) TvGroup(Icons.lend, t.session("leave.giveBackTheComputer"), "", plain, onFocus = { if (it) ui.panel = null }) { ui.giveBackConfirm = true }
                    TvGroup(Signs.leave, leaveWord(ui), "", plain, red = true, onFocus = { if (it) ui.panel = null }) { ui.leave() }
                } }
            }
        }
        if (ui.menuOpen) Row(Modifier.align(Alignment.BottomCenter).padding(start = 64.dp, end = 64.dp, bottom = 26.dp).fillMaxWidth(), Arrangement.SpaceBetween) {
            val hint = t.session(if (ui.panel == null) "tv.backOrCloseTheMenu" else "tv.backPreviousLevelBackTo")
            Help { Combo(hint) }
            Help { KText(t.session("tv.whileTheMenuIsOpen"), KnStyle.body(22.88f, leading = 1.35f), color = Glass.text, maxLines = 1, shaded = false, fit = true) }
        }
    }
}

@Composable
private fun Computer(ui: SessionUi) = Row(Modifier.heightIn(min = 122.dp).padding(horizontal = 0.8f.em), Arrangement.spacedBy(0.62f.em), Alignment.CenterVertically) { Mark(57.2.dp); Two(boardName(ui), under(ui), Modifier.widthIn(max = 9.5f.em).width(androidx.compose.foundation.layout.IntrinsicSize.Max), balance = true) }

@Composable private fun Help(content: @Composable () -> Unit) = Box(Modifier.ground(Glass.pane, CutShape(9.dp)).padding(horizontal = 18.3.dp, vertical = 8.dp)) { content() }

/** Une marge de chaque côté, au pixel près ensemble : arrondies chacune de son côté, elles se perdraient sur quatre touches. */
private fun Modifier.around(d: androidx.compose.ui.unit.Dp) = layout { m, c -> val all = kotlin.math.ceil(d.toPx() * 2).toInt(); val q = m.measure(c); layout(q.width + all, q.height) { q.place(all / 2, 0) } }

private val glow = listOf(0f to 0f, 0.15f to 0.02f, 0.3f to 0.11f, 0.42f to 0.23f, 0.5f to 0.27f, 0.58f to 0.23f, 0.7f to 0.11f, 0.85f to 0.02f, 1f to 0f)

/** « Retour ou L1 + R1 + Start + Select : fermer le menu » : {c} devient les quatre touches. */
@Composable
internal fun Combo(text: String, size: Float = 22.88f) {
    val style = KnStyle.body(size, leading = 1.35f)
    val key = size * 0.8f
    Row(verticalAlignment = Alignment.CenterVertically) {
        // Devant « : », l'espace des maquettes est ici une espace entière.
        text.replace("\u202F:", "\u00A0:").split("{c}").forEachIndexed { i, part ->
            // Les touches dépassent de la ligne sans l'agrandir.
            if (i > 0) Row(Modifier.padding(horizontal = (size * 0.1f).dp).layout { m, c -> val q = m.measure(c); val h = (size * 1.35f).dp.roundToPx(); layout(q.width, h) { q.place(0, (h - q.height) / 2) } }.semantics { contentDescription = "L1 + R1 + Start + Select" }, Arrangement.Start, Alignment.CenterVertically) {
                listOf("L1", "R1", "Start", "Select").forEachIndexed { k, name ->
                    if (k > 0) KText("+", KnStyle.body(size * 0.85f, leading = 1.35f), Modifier.around((size * 0.28f).dp), color = Color(0x99E3EDF0), spoken = "", shaded = false)
                    val big = key.dp
                    val small = (key * 0.3f).dp
                    val shape = when (k) { 0 -> RoundedCornerShape(big, small, small, small); 1 -> RoundedCornerShape(small, big, small, small); else -> RoundedCornerShape((key * 0.95f).dp) }
                    Box(Modifier.height((key * 1.95f).dp).background(Color(0x21E3EDF0), shape).border(1.dp, Color(0x6BE3EDF0), shape).around((key * 0.62f).dp), Alignment.Center) { KText(name, KnStyle.body(key, 600, 1f), color = Glass.text, spoken = "", shaded = false) }
                }
            }
            if (part.isNotBlank()) KText(part.trim(' '), style, Modifier.padding(start = if (part.startsWith(' ')) (size * 0.21f).dp else 0.dp, end = if (part.endsWith(' ')) (size * 0.21f).dp else 0.dp), Glass.text, maxLines = 1, shaded = false, fit = true)
        }
    }
}

@Composable
private fun TvGroup(icon: String, title: String, state: String, modifier: Modifier = Modifier, open: Boolean = false, live: Boolean = false, red: Boolean = false, onFocus: (Boolean) -> Unit, go: () -> Unit) =
    // Sans sa valeur à l'écran, le lecteur d'écran la dit encore : « Partager, Avec un code ».
    Command(go, modifier, 12.dp, if (open) Glass.middle else Color.Transparent, label = if (LocalSlim.current && state.isNotEmpty()) "$title, $state" else null, onFocus = onFocus) {
        Column(Modifier.heightIn(min = 122.dp).padding(horizontal = (if (LocalSlim.current) 0.62f else 0.85f).em), Arrangement.spacedBy(0.27f.em, Alignment.CenterVertically)) {
            Sign(icon, 1.54f, if (red) Glass.leave else Glass.soft)
            if (red) KText(title, KnStyle.body(26f, 600, 1.22f), color = ink(Glass.leave), maxLines = 1, shaded = false, fit = true) else Two(title, if (LocalSlim.current) "" else state, live = live)
        }
    }

/** Les commandes réparties sur la largeur ; trop larges ensemble, elles se resserrent toutes autant. */
@Composable
private fun Shared(modifier: Modifier, slim: Boolean, onSlim: () -> Unit, content: @Composable () -> Unit) {
    val em = LocalEm.current
    androidx.compose.ui.layout.Layout(content, modifier) { all, c ->
    val natural = all.map { it.maxIntrinsicWidth(androidx.compose.ui.unit.Constraints.Infinity) }
    // Les marges ne se resserrent pas : c'est la place des mots qui se partage.
    val pad = (1.7f * em).dp.roundToPx()
    val least = all.map { it.minIntrinsicWidth(androidx.compose.ui.unit.Constraints.Infinity) }
    val room = c.maxWidth
    // D'abord sans les valeurs, sur une ligne : les noms gardent leur taille.
    if (!slim && natural.sum() > room) onSlim()
    // Trop large : d'abord les mots qui peuvent passer à la ligne, puis tous.
    val widths = when {
        natural.sum() <= room -> natural
        least.sum() < room -> { val f = (room - least.sum()) / (natural.sum() - least.sum()).toFloat(); natural.mapIndexed { i, n -> least[i] + ((n - least[i]) * f).toInt() } }
        else -> { val f = (room - pad * all.size) / (least.sum() - pad * all.size).coerceAtLeast(1).toFloat(); least.map { (pad + ((it - pad) * f).toInt()).coerceAtLeast(0) } }
    }
    // Ce qui reste se partage également, et chaque commande prend toute sa part.
    val own = all.map { it.parentData == Own }
    val more = ((room - widths.sum()) / own.count { !it }.coerceAtLeast(1).toFloat()).coerceAtLeast(0f)
    var x = 0f
    val placed = all.mapIndexed { i, m -> val a = x; x += widths[i] + if (own[i]) 0f else more; a.roundToInt() to m.measure(androidx.compose.ui.unit.Constraints(minWidth = x.roundToInt() - a.roundToInt(), maxWidth = x.roundToInt() - a.roundToInt(), maxHeight = c.maxHeight)) }
    val h = placed.maxOf { it.second.height }
    layout(room, h) { placed.forEach { (at, q) -> q.place(at, (h - q.height) / 2) } }
}
}

/** Une commande qui garde sa largeur : le reste de la place va aux autres. */
private object Own : androidx.compose.ui.layout.ParentDataModifier { override fun androidx.compose.ui.unit.Density.modifyParentData(parentData: Any?): Any = Own }

/** La barre de la télé n'a pas la place des valeurs (« Jeu · HEVC ») sous les noms. */
private val LocalSlim = androidx.compose.runtime.compositionLocalOf { false }

/** Le panneau suit le groupe qui a le focus, au-dessus de lui, jamais hors de l'image. */
@Composable
private fun BoxScope.TvPanel(ui: SessionUi, at: Map<Panel, Pair<Float, Float>>, inside: FocusRequester, groups: Map<Panel, FocusRequester>, gone: () -> Unit) {
    val p = ui.panel.takeIf { ui.menuOpen && it != null } ?: return
    val shape = CutShape(14.dp, 34.dp, top = true)
    val w = when (p) { Panel.STATS, Panel.CONTROLS -> if (ui.console != null) 858f else 1638f; Panel.PICTURE -> 832f; else -> 858f }
    val c = at[p]?.let { (a, b) -> (a + b) / 2 } ?: 960f
    val x = if (p == Panel.PICTURE || p == Panel.SHARE) 1856 - w else (c - w / 2).coerceIn(64f, 1856 - w)
    Box(Modifier.align(Alignment.BottomStart).offset(x = x.dp).padding(bottom = 250.dp).width(w.dp).heightIn(max = 788.dp).ground(Glass.pane, shape, Glass.line).edge(34.dp)
        .onFocusChanged { ui.inPanel = it.hasFocus }.focusRequester(inside)
        // On en sort par le bas, vers son groupe ; à gauche et à droite, on y reste.
        .focusProperties { onExit = { when (requestedFocusDirection) { FocusDirection.Down -> groups.getValue(p).requestFocus(); FocusDirection.Left, FocusDirection.Right, FocusDirection.Up -> cancelFocusChange() } } }.focusGroup()) {
        Column {
            Column(Modifier.fillMaxWidth().heightIn(min = 84.dp).padding(horizontal = 1.5f.em), Arrangement.Center) {
                KText(title(ui, p), KnStyle(false, 640, 112f, 31.2f, 1.06f, -0.02f), color = Glass.text, maxLines = 2, title = true, shaded = false, fit = true)
                if (p == Panel.PICTURE) KText(receivedLine(ui), KnStyle(false, 450, 84f, 20.8f, 1.3f), Modifier.padding(top = 0.15f.em), Glass.text, maxLines = 1, shaded = false, fit = true)
            }
            Scrolled(ui.bottom, Modifier.weight(1f, fill = false)) { Box(Modifier.padding(start = 1.5f.em, end = 1.5f.em, bottom = 1.3f.em)) { CompositionLocalProvider(fr.leslignesclaires.kybernow.ui.cristal.LocalGone provides gone) { PanelBody(ui, p) } } }
        }
    }
}
