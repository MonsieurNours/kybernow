package fr.leslignesclaires.kybernow.session.bar

import fr.leslignesclaires.kybernow.core.Near
import fr.leslignesclaires.kybernow.core.NearWhat
import fr.leslignesclaires.kybernow.model.NearCenter.Answer
import fr.leslignesclaires.kybernow.core.Lend
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.runtime.produceState
import fr.leslignesclaires.kybernow.ui.cristal.Held
import fr.leslignesclaires.kybernow.ui.cristal.take
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.Spacer
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.focusGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.session.Capsule
import fr.leslignesclaires.kybernow.session.PyroNotice
import fr.leslignesclaires.kybernow.session.Sc
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.session.capsuleText
import fr.leslignesclaires.kybernow.session.otherNetwork
import fr.leslignesclaires.kybernow.session.pyroNotice
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Available
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.JourneyField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import androidx.compose.ui.semantics.clearAndSetSemantics
import fr.leslignesclaires.kybernow.core.IdleNotice
import kotlinx.coroutines.delay
import kotlin.math.roundToInt

/** Un geste proposé par un avis. */
/** [first] : il a le focus d'office, même si un autre bouton est le plus visible ; [enabled] : faux, il attend une réponse. */
internal class Offer(val title: String, val primary: Boolean = false, val first: Boolean = false, val enabled: Boolean = true, val go: () -> Unit)

/** Un avis : un seul à la fois, en haut de l'image ; en bas quand un menu est ouvert. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun NoticeCard(text: String, modifier: Modifier = Modifier, icon: String? = null, detail: String = "", warn: Boolean = false, spoken: String? = null, offers: List<Offer> = emptyList()) {
    val e = LocalEm.current
    val page = LocalOnPage.current
    val onPage = page != null
    val tv = LocalTv.current
    val p = LocalCristal.current
    // Une demande reste jusqu'à deux minutes : la page lui laisse la place. Un avis bref passe devant, puis s'en va.
    if (page != null && offers.isNotEmpty()) androidx.compose.runtime.DisposableEffect(page) { onDispose { page.taken = 0 } }
    BoxWithConstraints(if (page != null && offers.isNotEmpty()) modifier.onGloballyPositioned { page.taken = it.boundsInRoot().bottom.roundToInt() } else modifier) {
        val narrow = maxWidth < 600.dp
        // Trois réponses : le texte a toute la largeur, elles se suivent dessous.
        val many = offers.size > 2
        val words = @Composable { m: Modifier ->
            Column(m) {
                KText(text, KnStyle.body(e, if (detail.isEmpty()) 400 else 620, 1.3f), color = Glass.text, spoken = spoken, shaded = false)
                if (detail.isNotEmpty()) KText(detail, KnStyle.body(e * 0.95f, leading = 1.3f), color = Glass.soft, shaded = false)
            }
        }
        val acts = @Composable { offers.forEach { Act(it.title, it.go, primary = it.primary, enabled = it.enabled, small = !tv) } }
        Row(
            Modifier.widthIn(max = if (tv) 960.dp else 46f.em).ground(if (onPage) Glass.pane.copy(alpha = 1f) else Glass.pane, CutShape(if (tv) 12.dp else 8.dp, 12.dp), if (onPage) Glass.line else Color.Unspecified).heightIn(min = if (tv) 84.dp else 48.dp)
                .padding(start = 1.05f.em, end = 1.4f.em, top = 0.5f.em, bottom = 0.5f.em).semantics { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(0.6f.em), Alignment.CenterVertically,
        ) {
            if (icon != null) Sign(icon, 1.47f, if (warn) p.warn else Glass.soft)
            Column(Modifier.weight(1f, fill = false)) {
                words(Modifier)
                if ((narrow || many) && offers.isNotEmpty()) FlowRow(Modifier.padding(top = 0.4f.em).then(if (many && !narrow) Modifier.align(Alignment.End) else Modifier), Arrangement.spacedBy(0.5f.em), Arrangement.spacedBy(0.3f.em)) { acts() }
            }
            if (!narrow && !many) acts()
        }
    }
}

private fun icon(c: Capsule): String? = when (c) {
    is Capsule.GamepadConnected, Capsule.PadsUnavailable -> Icons.pad
    is Capsule.ShareRequest, is Capsule.LendRequest, is Capsule.ShareRights, is Capsule.LendNotice, is Capsule.LendHostNotice -> Icons.guests
    is Capsule.RecordingNotice -> Icons.recordings
    Capsule.ByRelay, is Capsule.PathNotice -> Signs.globe
    is Capsule.NearNotice -> Icons.suite
    is Capsule.Back, Capsule.PictureLightened -> Icons.ok
    is Capsule.MicNotice, Capsule.MicNoAccess -> Icons.micro
    is Capsule.CameraNotice -> Signs.camera
    is Capsule.PenNotice -> Icons.stylet
    is Capsule.TitleNotice -> if (c.problem) Icons.aide else Icons.apps
    else -> null
}

@Composable
fun Notices(ui: SessionUi, modifier: Modifier = Modifier) = CompositionLocalProvider(LocalEm provides if (ui.tv) 26f else 16f) {
    val t = texts()
    val c by ui.state.capsule.collectAsState()
    val tv = ui.tv
    val low = !tv && ui.barOpen && ui.panel != null
    BoxWithConstraints(modifier.fillMaxSize().windowInsetsPadding(if (LocalOnPage.current != null) WindowInsets.safeDrawing else WindowInsets.displayCutout)) {
        // Un avis à boutons ne se pose jamais sur le tiroir : à côté s'il y a la place, sinon il attend qu'il se ferme. À la
        // télé, un panneau ouvert le cache de même.
        val beside = maxWidth > 600.dp && maxWidth - 416.dp >= 300.dp
        val quiet = if (tv) ui.menuOpen && ui.panel != null else ui.barOpen && !beside
        val aside = if (!tv && ui.barOpen && beside) 416.dp else 0.dp
        val pyro = pyroNotice(ui)
        val network = otherNetwork(ui)
        val capsule = c?.takeUnless { it is Capsule.Reconnecting || it is Capsule.ResolutionLowered && pyro != null }
        val near = ui.near?.let { n -> n.request(n.center.request.collectAsState().value) }
        // La session passe à un autre appareil : elle reste ici jusqu'à sa première image.
        val next = ui.near?.let { n -> n.center.leaving.collectAsState().value[n.computer] }
        val asks = next != null || capsule is Capsule.ShareRequest || capsule is Capsule.LendRequest || capsule is Capsule.Weak || capsule == null || near != null
        val answers = asks && !quiet && (capsule != null || near != null || next != null || pyro != null || network != null)
        if (tv) SideEffect { ui.noticeAsks = answers }
        if (asks && quiet) return@BoxWithConstraints
        Box(Modifier.fillMaxSize().padding(horizontal = 14.dp, vertical = if (tv) 44.dp else 14.dp).padding(end = if (asks) aside else 0.dp).then(if (tv && answers) Modifier.focusRequester(ui.notice).focusGroup() else Modifier), if (low && !asks) Alignment.BottomCenter else Alignment.TopCenter) { when {
            next != null -> Held(next.id) { NoticeCard(Near.word("moves_title", "device" to next.name), icon = Icons.suite, detail = Near.word("moves_text"), offers = listOf(Offer(t.session("addDisplay.cancel")) { ui.near?.let { it.center.end(it.computer, next.id) } })) }
            // C'est à qui se sert de l'ordinateur d'y répondre, sans que l'image soit couverte.
            near != null -> Held(near.id) {
                val say = { a: Answer -> ui.near?.center?.answer(near.id, a); Unit }
                NoticeCard(near.title, icon = if (near.what == NearWhat.SCREEN) Icons.ecranplus else Icons.suite, detail = (listOf(near.text) + near.stops).joinToString(" "),
                    // Rendre sa session se demande aussi pour la suite ; la réponse du moment reste la principale.
                    offers = if (near.what == NearWhat.BRING) listOf(Offer(t.session("common.decline")) { say(Answer.NO) }, Offer(t.link("titles.request.toujours")) { say(Answer.ALWAYS) }, Offer(t.link("titles.request.une"), true) { say(Answer.ONCE) })
                    else listOf(Offer(t.session("common.decline")) { say(Answer.NO) }, Offer(t.session("common.accept"), true) { say(Answer.ONCE) }))
            }
            capsule is Capsule.ShareRequest -> Held(capsule) { NoticeCard(capsuleText(capsule), icon = Icons.guests, offers = answers(t, ui.state.share.collectAsState().value?.requests?.firstOrNull { it.name == capsule.name }?.let { r -> { ok: Boolean -> if (ok) ui.actions.shareAccept(r) else ui.actions.shareRefuse(r); ui.state.dismiss() } }) { ui.shareOpen = true }) }
            capsule is Capsule.LendRequest -> Held(capsule) { LendAsk(ui, capsule) }
            capsule is Capsule.Weak -> NoticeCard(
                capsuleText(capsule), icon = Signs.pulse, detail = t.session("weakNetwork.theBitrateWentFromTo", "n" to "${capsule.from}", "m" to "${capsule.to}"), warn = true,
                offers = listOfNotNull(Offer(t.session("weakNetwork.seeWhy"), !ui.canLighten()) { ui.state.dismiss(); ui.statsOpen = true }, if (ui.canLighten()) Offer(t.session("weakNetwork.lightenThePicture"), true) { ui.actions.lighten() } else null),
            )
            capsule != null -> NoticeCard(capsuleText(capsule), icon = icon(capsule))
            pyro != null -> Pyro(ui, pyro)
            network != null -> NoticeCard(network.title, icon = Icons.network, detail = network.text, warn = true, offers = listOf(Offer(network.action, true) { network.go() }, Offer(t.session("common.close")) { network.close() }))
        } }
    }
}

/** Un ami demande l'ordinateur, ou son créneau commence : la réponse se donne ici, et l'avis reste jusqu'à ce que l'ordinateur l'ait prise. */
@Composable
private fun LendAsk(ui: SessionUi, c: Capsule.LendRequest) {
    val t = texts()
    val r = ui.state.lend.collectAsState().value?.requests?.firstOrNull { it.id == c.id }
    var answered by remember(c) { mutableStateOf(false) }
    val say = { ok: Boolean -> if (r != null) { answered = true; ui.actions.lendAnswer(r, ok) } }
    val trouble = ui.lendError?.takeIf { answered }
    NoticeCard(
        // Un créneau convenu n'est pas une demande : l'ordinateur sera prêté à la fin du compte. Lu une fois, pas chaque seconde.
        if (c.slot) lendSlotText(ui, c.id) else capsuleText(c), icon = Icons.lend, warn = trouble != null, spoken = if (c.slot) stringResource(R.string.lend_slot_start, c.name) else null,
        detail = trouble ?: if (c.slot) t.settings("lend.sTimeSlot", "a" to c.name) + ". " + t.settings("lend.yourSessionWillCloseNot") else stringResource(R.string.lend_accept_closes),
        offers = when {
            r == null -> emptyList()
            c.slot -> listOf(Offer(t.settings("lend.notThisTime"), enabled = !ui.lendBusy) { say(false) }, Offer(t.settings("lend.gotIt"), true, enabled = !ui.lendBusy) { ui.state.dismiss() })
            else -> listOf(Offer(t.session("common.decline"), enabled = !ui.lendBusy) { say(false) }, Offer(t.session("common.accept"), true, enabled = !ui.lendBusy) { say(true) })
        },
    )
}

/** « L'ordinateur lui est prêté dans 1:58. », qui avance chaque seconde. */
@Composable
internal fun lendSlotText(ui: SessionUi, id: String): String {
    fun left() = (ui.state.lendLeft(id) + 999) / 1000
    val now by produceState(left(), id) { while (true) { delay(1000); value = left() } }
    return texts().settings("lend.theComputerIsLentTo", "t" to Lend.countdown(now))
}

private fun answers(t: Texts, answer: ((Boolean) -> Unit)?, see: () -> Unit) =
    if (answer == null) listOf(Offer(t.session("common.show"), true, go = see)) else listOf(Offer(t.session("common.decline")) { answer(false) }, Offer(t.session("common.accept"), true) { answer(true) })

@Composable
private fun Pyro(ui: SessionUi, n: PyroNotice) =
    NoticeCard(n.title, icon = Signs.pulse, detail = n.text, warn = true, offers = listOf(Offer(stringResource(R.string.pyrowave_switch_hevc), true) { ui.actions.switchToHevc() }, Offer(texts().session("common.close")) { ui.pyroBanner = false }))

/** Menu fermé, en haut à gauche : l'enregistrement et son temps, la caméra, le micro. */
@Composable
fun Witnesses(ui: SessionUi) = CompositionLocalProvider(LocalEm provides if (ui.tv) 26f else 16f) {
    val t = texts()
    val rec by ui.state.recording.collectAsState()
    val camera by ui.state.cameraState.collectAsState()
    // Menu ouvert à la télé : la barre le dit elle-même, en rouge.
    val recording = rec?.active == true && !(ui.tv && ui.menuOpen)
    val mic = ui.mic.sent && !ui.barOpen
    val cam = camera == 2 && !ui.barOpen
    if (!ui.passageDone || ui.leaving || !recording && !mic && !cam) return@CompositionLocalProvider
    val tv = ui.tv
    val chip = @Composable { label: String, content: @Composable () -> Unit ->
        Row(Modifier.ground(Glass.pane, CutShape(6.dp)).heightIn(min = if (tv) 54.dp else 32.dp).padding(horizontal = 0.63f.em).semantics { contentDescription = label }, Arrangement.spacedBy(0.4f.em), Alignment.CenterVertically) { content() }
    }
    Row(Modifier.windowInsetsPadding(WindowInsets.displayCutout).padding(if (tv) 44.dp else 14.dp), Arrangement.spacedBy(6.dp)) {
        if (recording) chip(t.session("recording.recording")) {
            Sign(Signs.dot, 1.02f, LocalCristal.current.bad, filled = true)
            KText(t.session("recording.recording"), KnStyle.body(LocalEm.current * 0.9f, 560), color = Glass.text, spoken = "", shaded = false)
            KText(recordingTime(ui), KnStyle.mono(LocalEm.current * 0.76f, tracking = -0.035f), color = Glass.text, spoken = "", shaded = false)
        }
        if (cam) chip(stringResource(R.string.camera_indicator)) { Sign(Signs.camera, 1.2f, Glass.text) }
        if (mic) chip(ui.mic.label + ", " + ui.mic.tile) { Sign(Icons.micro, 1.2f, Glass.text) }
    }
}

/** « Garder à l'écran » : la latence, les images par seconde, le débit. */
@Composable
fun Pinned(ui: SessionUi, modifier: Modifier = Modifier) = CompositionLocalProvider(LocalEm provides if (ui.tv) 26f else 16f) {
    val t = texts()
    val s by ui.state.second.collectAsState()
    val x = s ?: return@CompositionLocalProvider
    val locale = LocalConfiguration.current.locales[0]
    val pad = if (ui.tv) 44.dp else 12.dp
    Row(modifier.padding(pad).padding(bottom = if (ui.tv && ui.menuOpen) 220.dp else 0.dp).ground(Glass.pane, CutShape(6.dp)).padding(horizontal = 0.8f.em, vertical = 0.45f.em), Arrangement.spacedBy(1.1f.em)) {
        for (v in listOfNotNull(x.latencyMs?.let { t.session("common.ms", "n" to String.format(locale, "%.1f", it)) }, t.session("common.fps", "n" to "${x.fps}"), t.session("common.mbitS", "n" to "${x.mbps.roundToInt()}")))
            KText(v, KnStyle.mono(LocalEm.current * 0.84f, tracking = -0.035f), color = Glass.text, shaded = false)
    }
}

// Au centre : ce qui demande une réponse

/** Une question, par-dessus tout : elle garde la manette et le clavier. [split] : l'image se fend le long de la couture. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun Question(title: String, text: String, offers: List<Offer>, split: Boolean = false, note: String = "", focus: Boolean = false, body: (@Composable () -> Unit)? = null) {
    val e = LocalEm.current
    val tv = LocalTv.current
    val first = remember { FocusRequester() }
    // Tant qu'elle est là, le focus lui revient : le menu qui se ferme dessous ne l'emporte pas avec lui.
    var lost by remember { mutableIntStateOf(0) }
    val had = remember { booleanArrayOf(false) }
    LaunchedEffect(title, lost) { if (body == null || focus) { if (lost > 0) delay(32); take(first) { false } } }
    Box(Modifier.fillMaxSize().onFocusChanged { if (tv && had[0] && !it.hasFocus) lost++; had[0] = it.hasFocus }.focusGroup().pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent().changes.forEach { it.consume() } } }.drawBehind {
        drawRect(Color(0x99050709))
        if (split) rotate(-45f) {
            val h = (if (tv) 56 else 34).dp.toPx()
            val w = size.width + size.height
            val y = size.height / 2
            drawRect(Color(0xFF05070A), Offset(size.width / 2 - w, y - h / 2), androidx.compose.ui.geometry.Size(2 * w, h))
            for (d in listOf(-1, 1)) drawLine(Color(0x66E3EDF0), Offset(size.width / 2 - w, y + d * h / 2), Offset(size.width / 2 + w, y + d * h / 2), 1.5.dp.toPx())
        }
    }, Alignment.Center) {
        val cut = if (tv) 40.dp else 22.dp
        Column(Modifier.padding(12.dp).widthIn(max = 30f.em).ground(Color(0xF2090D12), CutShape(if (tv) 14.dp else 10.dp, cut), Glass.line).verticalScroll(rememberScrollState()).padding(1.7f.em, 1.7f.em, 1.7f.em, 1.6f.em).semantics { paneTitle = title }) {
            KText(title, KnStyle(false, 640, 112f, e * 1.55f, 1.06f, -0.02f), color = Glass.text, wrap = fr.leslignesclaires.kybernow.ui.cristal.Wrap.Balance, title = true, shaded = false)
            if (text.isNotEmpty()) KText(text, KnStyle.body(e, leading = 1.35f), Modifier.padding(top = 0.6f.em), Glass.soft, shaded = false)
            if (note.isNotEmpty()) KText(note, KnStyle.body(e, 560, 1.35f), Modifier.padding(top = 0.6f.em), Glass.text, shaded = false)
            if (body != null) Box(Modifier.padding(top = 1f.em)) { body() }
            FlowRow(Modifier.padding(top = 1.3f.em).fillMaxWidth(), Arrangement.spacedBy(0.5f.em), Arrangement.spacedBy(0.5f.em)) {
                val main = offers.indexOfFirst { it.first }.takeIf { it >= 0 } ?: offers.indexOfFirst { it.primary }.coerceAtLeast(0)
                offers.forEachIndexed { i, o -> Act(o.title, o.go, if (i == main) Modifier.focusRequester(first) else Modifier, primary = o.primary) }
            }
        }
    }
}

/** Une question est posée : le menu et les avis s'effacent dessous. */
@Composable
internal fun asked(ui: SessionUi): Boolean {
    val c by ui.state.capsule.collectAsState()
    val idle by ui.state.idle.collectAsState()
    return c is Capsule.Reconnecting && ui.passageDone || idle?.visible == true || ui.leaveAsk || ui.giveBackConfirm && ui.borrower || ui.typing
}

/**
 * « Vous êtes toujours là ? » : la première vraie action l'enlève (le cœur le voit), « Rester » aussi. Le temps se compte
 * ici, recalé à chaque signe de l'ordinateur ; un lecteur d'écran lit l'avis, pas le décompte.
 */
@Composable
private fun StillThere(ui: SessionUi, n: IdleNotice) {
    val t = texts()
    val p = LocalCristal.current
    val whole = remember(n.id) { (n.endsIn ?: 0).coerceAtLeast(1) }
    var left by remember(n.id) { mutableIntStateOf(n.endsIn ?: 0) }
    LaunchedEffect(n) { left = n.endsIn ?: 0; while (left > 0) { delay(1000); left-- } }
    Question(
        n.title, n.text, listOf(Offer(n.stay, true) { ui.actions.stay() }, Offer(t.session(if (ui.guest) "leave.leave" else "common.disconnect")) { ui.actions.quit() }),
        body = if (n.endsIn == null) null else ({
            Column(Modifier.clearAndSetSemantics { }) {
                KText(n.left.replace("{time}", "%d:%02d".format(left / 60, left % 60)), KnStyle.mono(LocalEm.current * 1.1f), color = if (left <= 30) p.warn else Glass.text, shaded = false)
                Spacer(Modifier.padding(top = 0.5f.em).fillMaxWidth().height(4.dp).drawBehind { drawRect(Glass.thin); drawRect(if (left <= 30) p.warn else p.accent, size = androidx.compose.ui.geometry.Size(size.width * left / whole, size.height)) })
            }
        }), focus = true,
    )
}

/** Partir pendant un enregistrement ou un partage, rendre l'ordinateur, taper du texte, une coupure. */
@Composable
fun Questions(ui: SessionUi) = CompositionLocalProvider(LocalEm provides if (ui.tv) 26f else 16f) {
    val t = texts()
    val c by ui.state.capsule.collectAsState()
    val again = c as? Capsule.Reconnecting
    val idle by ui.state.idle.collectAsState()
    when {
        // On appuyait encore dans le jeu quand l'image s'est coupée : cet appui ne déconnecte pas.
        again != null && ui.passageDone -> Held(Unit) { Question(t.session("connectionLost.theConnectionDropped"), t.session("connectionLost.yourComputerKeepsRunningThe"), listOfNotNull(Offer(t.session(if (ui.guest) "leave.leave" else "common.disconnect")) { ui.actions.quit() }, Offer(t.session("connectionLost.tryAgain"), true) { ui.actions.tryAgain() }.takeIf { ui.settings != null }), true, t.session("connectionLost.reconnecting") + " ${again.attempt} / ${again.max}") }
        idle?.visible == true -> idle?.let { StillThere(ui, it) }
        ui.leaveAsk -> {
            val rec = ui.state.recording.collectAsState().value?.active == true
            val guests = ui.state.share.collectAsState().value?.guests.orEmpty()
            val who = if (guests.size == 1) t.session("count.n1Guest") else t.session("count.guests", "n" to "${guests.size}")
            Question(
                t.session("leave.disconnectFrom", "n" to ui.computerName), listOfNotNull(if (rec) t.session("leave.recordingStopsAndTheFile") else null, if (guests.isNotEmpty()) t.session("leave.sharingStops", "n" to who) else null).joinToString(" "),
                // Un OK de trop ne coupe ni l'enregistrement, ni le partage.
                listOf(Offer(t.session("leave.stay"), first = true) { ui.leaveAsk = false }, Offer(t.session("common.disconnect"), true) { ui.actions.quit(); ui.leaveAsk = false }),
            )
        }
        ui.giveBackConfirm && ui.borrower -> Question(
            t.session("leave.giveTheComputerBackTo", "n" to ui.lender), t.session("leave.disconnectingClosesTheSessionYou") + " " + t.session("leave.givingItBackEndsThe"),
            listOf(Offer(t.session("leave.stay"), first = true) { ui.giveBackConfirm = false }, Offer(t.session("common.disconnect")) { ui.giveBackConfirm = false; ui.actions.quit() }, Offer(t.session("leave.giveBackTheComputer"), true) { ui.actions.giveBack() }),
        )
        ui.typing -> {
            var text by remember { mutableStateOf("") }
            fun send(enter: Boolean) { ui.actions.text(text); if (enter) ui.actions.key(Sc.ENTER); text = ""; ui.typing = false }
            Question(
                t.session("tvMouse.typeText"), "",
                listOf(Offer(stringResource(R.string.session_send), true) { send(false) }, Offer(stringResource(R.string.session_send_enter)) { send(true) }, Offer(t.session("common.close")) { ui.typing = false }),
            ) { JourneyField("", text, { text = it }, Modifier.fillMaxWidth(), focusFirst = true) }
        }
    }
}

/** L'avis se pose sur une page de texte, pas sur l'image : il ne laisse rien voir au travers. */
internal val LocalOnPage = androidx.compose.runtime.staticCompositionLocalOf<OnPage?> { null }

/** [taken] : la hauteur qu'une demande occupe en haut de la page, en pixels. */
internal class OnPage { var taken by mutableStateOf(0) }
