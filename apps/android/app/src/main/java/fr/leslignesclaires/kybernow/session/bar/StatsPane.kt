package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.model.PadLink
import fr.leslignesclaires.kybernow.session.SessionUi
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.max
import kotlin.math.roundToInt

private val STEPS = listOf("capture", "encoding", "sending", "network", "decoding", "display")
private val PLASTER = Color(0xFFE3EDF0)

/** Statistiques : la latence en grand, le trajet d'une image, les courbes, puis les mesures une par ligne. */
@Composable
internal fun StatsPane(ui: SessionUi) {
    val t = texts()
    val e = LocalEm.current
    val sec by ui.state.second.collectAsState()
    val locale = LocalConfiguration.current.locales[0]
    fun n(v: Double?) = v?.takeIf { it >= 0 }?.let { String.format(locale, "%.1f", it) } ?: "—"
    val first = sec ?: return Note(stringResource(R.string.stats_waiting), size = 1f)
    val mode by ui.state.mode.collectAsState()
    val frame = mode?.third?.takeIf { it > 0 }?.let { 1000.0 / it }
    val left = @Composable {
        Column(Modifier.fillMaxWidth()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                KText(n(first.latencyMs), KnStyle(false, 620, 118f, e * 3.3f, 1f, -0.035f), Modifier.alignByBaseline(), Glass.text, shaded = false)
                KText("ms", KnStyle.body(e * 1.3f, 560), Modifier.alignByBaseline().padding(start = 0.35f.em), Glass.text, shaded = false)
                KText(t.session("statistics.fromCaptureToYourScreen"), KnStyle.body(e, leading = 1.35f), Modifier.alignByBaseline().padding(start = 0.75f.em), Glass.soft, shaded = false)
            }
            Path(first.chain, frame, ::n)
        }
    }
    val right = @Composable { Curves(ui, frame, ::n) }
    if (LocalTv.current) Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(2f.em)) {
        // Une télé ne défile que par ses commandes : tout tient à l'écran, le bilan passe à gauche.
        Column(Modifier.weight(1f)) { left(); Gap(1.2f); Pin(ui); DirectPath(ui); Losses(ui, first) }
        Box(Modifier.weight(1f)) { right() }
    } else Column(Modifier.fillMaxWidth()) { left(); Gap(1.2f); Pin(ui); DirectPath(ui); Gap(1.2f); right() }
}

/** Depuis le début de la session, et la part des images mesurées. */
@Composable
private fun Losses(ui: SessionUi, sec: fr.leslignesclaires.kybernow.session.Second) {
    val totals by ui.state.totals.collectAsState()
    // Rien de perdu : le tableau d'à côté le dit déjà.
    if (LocalTv.current && totals.first + totals.second == 0 && (sec.fps <= 0 || measured(sec) in listOf(0, 100))) return
    Note(stringResource(R.string.stats_session_losses, totals.first, totals.second) + if (LocalTv.current && sec.fps > 0) " · " + texts().session("statistics.measurements") + " " + stringResource(R.string.stats_measured, measured(sec)) else "", Modifier.padding(top = 0.4f.em), 0.84f)
}

private fun measured(s: fr.leslignesclaires.kybernow.session.Second) = (100 * s.measured / s.fps).coerceIn(0, 100)

@Composable private fun Pin(ui: SessionUi) = Switch(texts().session("statistics.keepOnScreen"), ui.pinned) { ui.pinned = it }

/** « Connexion directe », hors de chez soi, pour qui tient la session (docs/connexion-directe.md). */
@Composable
private fun DirectPath(ui: SessionUi) {
    val route by ui.state.route.collectAsState()
    val (state, text) = ui.state.direct.collectAsState().value ?: return
    if (!fr.leslignesclaires.kybernow.ui.cristal.Available.directPath || ui.guest || ui.borrower || route?.viaRelay != true) return
    // 1 : Admin ne l'autorise pas.
    Switch(texts().settings("setting.directe.label"), ui.settings?.direct == true && state != 1, text.replace("{n}", ui.hostName), enabled = state != 1) { on -> ui.actions.change { it.copy(direct = on) } }
}

/** Le plâtre pour l'ordinateur, le trait blanc pour le réseau, la teinte pour cet appareil ; un pointillé à la durée d'une image. */
@Composable
private fun Path(chain: DoubleArray?, frame: Double?, n: (Double?) -> String) {
    val t = texts()
    val e = LocalEm.current
    val p = LocalCristal.current
    val tv = LocalTv.current
    val v = STEPS.indices.map { chain?.getOrNull(it)?.takeIf { x -> x >= 0 } }
    val scale = max(v.sumOf { it ?: 0.0 }, frame ?: 0.0).takeIf { it > 0 }?.times(1.06) ?: 1.0
    val label = 6.2f
    val value = 2.9f
    Box(Modifier.fillMaxWidth().padding(top = 1.5f.em)) {
        if (frame != null) Box(Modifier.matchParentSize().padding(start = (label * 0.92f).em, end = (value * 0.92f).em).drawBehind {
            val x = (frame / scale).toFloat() * size.width
            drawLine(Color(0x6BE3EDF0), Offset(x, (1.25f * e).dp.toPx()), Offset(x, size.height), 1.5.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
        })
        Column(Modifier.fillMaxWidth()) {
            Box(Modifier.fillMaxWidth().heightIn(min = 1.3f.em)) {
                if (frame != null) KText(t.session("statistics.n1Frame"), KnStyle.body(e * 0.84f), Modifier.layout { m, c -> val q = m.measure(c.copy(minWidth = 0)); val from = (label * 0.92f * e).dp.toPx(); val to = c.maxWidth - (value * 0.92f * e).dp.toPx(); layout(c.maxWidth, q.height) { q.place((from + (frame / scale).toFloat() * (to - from) - q.width / 2f).roundToInt(), 0) } }, Glass.soft, shaded = false)
            }
            var at = 0.0
            for ((title, range, color) in listOf(Triple("onTheComputer", 0..2, PLASTER), Triple("network", 3..3, Color.White), Triple("onThisDevice", 4..5, p.accent))) {
                val alone = range.first == range.last
                if (range.first > 0) Gap(0.75f)
                if (!alone) Row(Modifier.fillMaxWidth()) {
                    KText(t.session("statistics.$title"), KnStyle.body(e * 0.92f, 600, 1.35f), Modifier.weight(1f), Glass.text, shaded = false)
                    KText(n(range.sumOf { v[it] ?: 0.0 }.takeIf { chain != null }), KnStyle.mono(e * 0.773f, tracking = -0.035f), color = Glass.soft, shaded = false)
                }
                for (i in range) {
                    val from = at
                    val d = v[i] ?: 0.0
                    at += d
                    Row(Modifier.fillMaxWidth().heightIn(min = 1.61f.em).semantics { contentDescription = t.session("step." + STEPS[i]) + " : " + n(v[i]) + " ms" }, verticalAlignment = Alignment.CenterVertically) {
                        KText(t.session("step." + STEPS[i]), KnStyle.body(e * 0.92f, if (alone) 600 else 400), Modifier.width((label * 0.92f).em), if (alone) Glass.text else Glass.soft, maxLines = 1, spoken = "", shaded = false, fit = true)
                        Box(Modifier.weight(1f).height(if (tv) 16.dp else 10.dp).drawBehind {
                            if (d > 0) drawRoundRect(color, Offset((from / scale).toFloat() * size.width, 0f), Size(max((d / scale).toFloat() * size.width, 3.dp.toPx()), size.height), CornerRadius(2.dp.toPx()))
                        })
                        KText(n(v[i]), KnStyle.mono(e * 0.773f, tracking = -0.035f), Modifier.width((value * 0.92f).em), Glass.text, align = 1, spoken = "", shaded = false)
                    }
                }
            }
        }
    }
}

@Composable
private fun Curves(ui: SessionUi, frame: Double?, n: (Double?) -> String) {
    val t = texts()
    val e = LocalEm.current
    val sec = ui.state.second.collectAsState().value ?: return
    val history by ui.state.history.collectAsState()
    val rates by ui.state.bitrateHistory.collectAsState()
    val route by ui.state.route.collectAsState()
    val audio by ui.state.audioOutput.collectAsState()
    val pad by ui.state.padLatency.collectAsState()
    val link by ui.state.padLink.collectAsState()
    val trial by ui.state.trial.collectAsState()
    val target = sec.target
    val tv = LocalTv.current
    val rows = buildList {
        target?.let {
            add(t.session("statistics.targetBitrate") to fr.leslignesclaires.kybernow.session.targetBitrateText(it))
        }
        route?.let { add(t.session("statistics.connection") to Core.routeLabel(it.transport)) }
        add(t.session("statistics.network") to (sec.rttMs?.let { t.session("statistics.roundTripMs", "n" to n(it)) } ?: "—"))
        receivedLine(ui, false).takeIf { it.isNotEmpty() }?.let { add(t.session("group.picture") to it) }
        audio?.let { (_, buffer) -> add(t.session("group.sound") to stringResource(R.string.stats_sound_buffer, buffer)) }
        pad?.let { p ->
            val by = when (link) { PadLink.USB -> stringResource(R.string.stats_pad_usb); PadLink.WIRELESS -> stringResource(R.string.stats_pad_wireless); else -> null }
            add(stringResource(R.string.stats_row_pad) to listOfNotNull(stringResource(R.string.stats_pad_times, p.total, p.totalP95), by).joinToString(" · "))
        }
        add(t.session("statistics.lostFrames") to if (fr.leslignesclaires.kybernow.session.pyroActive(ui)) pyroLost(sec) else "${history.sumOf { it.lostFrames }}")
        add(t.session("statistics.lostPackets") to "${history.sumOf { it.lostPackets }}")
        add(t.session("statistics.keyframes") to "${history.sumOf { it.keyframes }}")
        if (!tv && sec.fps > 0) add(t.session("statistics.measurements") to stringResource(R.string.stats_measured, measured(sec)))
        ui.actions.cameraStatsLine()?.let { add(t.session("common.camera") to it) }
        trial?.let { add(stringResource(R.string.stats_row_trial) to stringResource(it.label)) }
    }
    // Beaucoup de lignes sur une télé : elles se serrent, et les courbes avec elles.
    val tight = tv && rows.size > 8
    Column(Modifier.fillMaxWidth()) {
        Curve(t.session("statistics.latency"), n(sec.latencyMs) + " ms", history.map { it.latencyMs }, frame, t.session("statistics.n1Frame"), tight)
        Gap(if (tv) 0.7f else 1f)
        Curve(t.session("statistics.bitrate"), t.session("common.mbitS", "n" to "${sec.mbps.roundToInt()}"), rates.map { it.mbps }, target?.mbps, t.session("statistics.targetBitrate"), tight)
        Gap(if (tv) 0.7f else 1f)
        for ((k, v) in rows) Row(Modifier.fillMaxWidth().padding(vertical = (if (tight) 0.1f else 0.2f).em), Arrangement.spacedBy(1.2f.em)) {
            KText(k, KnStyle.body(e * 0.92f, leading = 1.35f), color = Glass.soft, shaded = false)
            KText(v, KnStyle.body(e * 0.92f, leading = 1.35f), Modifier.weight(1f), Glass.text, align = 1, shaded = false)
        }
        sec.lowered?.let { l -> Note(Core.pyrowaveLowered(l.width, l.height, l.refresh, l.mbps), Modifier.padding(top = 0.4f.em), color = LocalCristal.current.warn) }
        if (!tv) Losses(ui, sec)
    }
}

/** En PyroWave : les images envoyées et jamais montrées, en part de la seconde. */
@Composable
private fun pyroLost(s: fr.leslignesclaires.kybernow.session.Second): String {
    val all = s.fps + s.lostFrames
    return String.format(LocalConfiguration.current.locales[0], "%.1f %%", if (all > 0) 100.0 * s.lostFrames / all else 0.0)
}

/** Trente secondes, la plus récente à droite ; [mark] : le repère en pointillé. */
@Composable
private fun Curve(title: String, now: String, points: List<Double?>, mark: Double?, markName: String, tight: Boolean) {
    val t = texts()
    val e = LocalEm.current
    val p = LocalCristal.current
    val path = remember { Path() }
    val area = remember { Path() }
    val top = max(points.maxOfOrNull { it ?: 0.0 } ?: 1.0, mark ?: 0.0).coerceAtLeast(0.001) * 1.18
    Column(Modifier.fillMaxWidth()) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(0.5f.em)) {
            KText(title, KnStyle.body(e, 600), Modifier.alignByBaseline(), Glass.text, shaded = false)
            KText(t.session("statistics.last30Seconds"), KnStyle.body(e * 0.87f), Modifier.alignByBaseline().weight(1f), Glass.soft, maxLines = 1, shaded = false, fit = true)
            KText(now, KnStyle.mono(e * 0.84f, tracking = -0.035f), Modifier.alignByBaseline(), Glass.text, shaded = false)
        }
        Box(Modifier.fillMaxWidth().padding(top = 0.35f.em, end = 0.35f.em).height(if (tight) 70.dp else if (LocalTv.current) 100.dp else 62.dp).semantics { contentDescription = "$title : $now" }.drawBehind {
            fun y(v: Double) = (size.height * (1 - v / top)).toFloat()
            drawRect(Glass.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx()))
            mark?.let { drawLine(Glass.soft, Offset(0f, y(it)), Offset(size.width, y(it)), 1.5.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 4.dp.toPx()))) }
            val step = size.width / 29
            var open = false
            path.reset()
            val from = 30 - points.size
            points.forEachIndexed { i, v -> if (v == null) open = false else { val x = (from + i) * step; if (open) path.lineTo(x, y(v)) else path.moveTo(x, y(v)); open = true } }
            // L'aire sous la courbe, quand elle est d'un seul tenant.
            if (points.size > 1 && points.none { it == null }) {
                area.reset(); area.addPath(path); area.lineTo(size.width, size.height); area.lineTo(from * step, size.height); area.close()
                drawPath(area, p.accent.copy(alpha = 0.13f))
            }
            drawPath(path, p.accent, style = Stroke(2.dp.toPx()))
            points.lastOrNull()?.let { drawCircle(Color(0xFF0B0F14), 6.dp.toPx(), Offset(size.width, y(it))); drawCircle(p.accent, 4.dp.toPx(), Offset(size.width, y(it))) }
        }) { if (mark != null) {
            // Au-dessus de son trait ; dessous quand la courbe passe tout près.
            val seen = points.filterNotNull()
            val under = seen.isNotEmpty() && kotlin.math.abs(seen.average() / mark - 1.05) < 0.3 && markName == t.session("statistics.n1Frame")
            KText(markName, KnStyle.body(e * 0.8f, leading = 1.2f), Modifier.layout { m, c -> val q = m.measure(c); layout(q.width, 0) { q.place(0, (c.maxHeight * (1 - mark / top) + q.height * (if (under) 0.12 else -1.04)).roundToInt()) } }, Glass.soft, spoken = "", shaded = false)
        } }
    }
}
