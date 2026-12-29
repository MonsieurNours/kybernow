package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Core
import fr.leslignesclaires.kybernow.core.Native
import fr.leslignesclaires.kybernow.core.RouteTransport
import fr.leslignesclaires.kybernow.model.Host
import fr.leslignesclaires.kybernow.model.LastSession
import fr.leslignesclaires.kybernow.model.Profile
import fr.leslignesclaires.kybernow.model.PyroWaveLink
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.slab
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.max

/** Tablette, fenêtre large : les rubriques à gauche, la page à droite. */
val LocalTablet = staticCompositionLocalOf { false }

/** Le chemin d'un plan 45° : ce qui est au-dessus de la coupe passant par le point ([x], [y]). */
internal fun Path.upperSide(w: Float, h: Float, sum: Float) { reset(); moveTo(0f, 0f); lineTo(sum, 0f); lineTo(sum - h, h); lineTo(0f, h); close() }

/** La vitre : l'image de l'ordinateur d'un côté de la coupe, celle d'ici de l'autre. Sans image encore, les deux moitiés seules. */
@Composable
internal fun Glazing(picture: ImageBitmap?, name: String, modifier: Modifier = Modifier, text: Float = 13.5f, radius: Dp = 12.dp) {
    val p = LocalCristal.current
    val t = texts()
    val path = remember { Path() }
    val big = LocalTv.current
    Box(modifier.clip(CutShape(radius)).semantics { contentDescription = t.settings("comparison.aria") }) {
        if (picture != null) Image(picture, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Spacer(Modifier.fillMaxSize().drawBehind { halves(path, size.width * 0.94f * (size.width + size.height) / (2 * size.width)) })
        Spacer(Modifier.fillMaxSize().drawBehind {
            val sum = (size.width + size.height) * 0.47f
            val w = (if (big) 4 else 2).dp.toPx()
            drawLine(p.accent.copy(alpha = 0.35f), Offset(sum, 0f), Offset(sum - size.height, size.height), w * 5)
            drawLine(Color(0xFFF4F1FF), Offset(sum, 0f), Offset(sum - size.height, size.height), w)
        })
        val tag = @Composable { word: String, m: Modifier -> Box(m.padding(if (big) 22.dp else 10.dp).ground(Color(0xD905070A), CutShape(if (big) 10.dp else 6.dp)).padding(horizontal = (text * 0.67f).dp, vertical = (text * 0.37f).dp)) { KText(word, KnStyle(false, 600, 100f, text, 1.2f), color = Color.White, spoken = "", shaded = false) } }
        tag(name, Modifier.align(Alignment.TopStart))
        tag(t.settings("comparison.ici"), Modifier.align(Alignment.BottomEnd))
    }
}

private val PLASTER = Brush.linearGradient(listOf(Color(0xFF2A2D31), Color(0xFF16191D)))
private val CRYSTAL = Brush.linearGradient(listOf(Color(0xFF1A1838), Color(0xFF2D2760)))

/** Deux moitiés le long d'une coupe à 45° : l'ordinateur en haut à gauche, cet appareil en bas à droite. */
internal fun DrawScope.halves(path: Path, sum: Float) {
    drawRect(CRYSTAL)
    path.upperSide(size.width, size.height, sum)
    clipPath(path) { drawRect(PLASTER) }
}

/** En tête d'« Image » : les quatre profils, la vitre, ce que le réglage change. */
@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
internal fun PictureLead(state: HostSettingsState, actions: HostSettingsActions, now: Planned) {
    val t = texts()
    val p = LocalCristal.current
    val set = state.host.settings
    val wide = LocalTablet.current
    Column {
        // Quatre de front, deux, ou un par ligne : ce que la page et la taille des textes laissent.
        val room = LocalPageWidth.current / LocalDensity.current.fontScale
        Profiles(state, actions, if (room >= 600) 4 else if (room >= 240) 2 else 1)
        if (set.custom) FlowRow(Modifier.padding(top = 10.dp), Arrangement.spacedBy(12.dp), Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            val from = t.settings("profils.noms.${set.profile.ordinal}")
            val n = listOf(set.codec != "auto", set.mbps != 0, set.transport != "auto").count { it }
            KText(t.settings("profils.perso"), KnStyle.body(15f, 620), color = p.accent)
            KText(t.settings("profils.depuis", "p" to from) + ", " + if (n > 1) t.settings("profils.ecart", "x" to "$n") else t.settings("profils.ecart1"), KnStyle.body(15f), color = p.muted)
            KButton(t.settings("profils.revenir", "p" to from), { actions.update { it.copy(codec = "auto", mbps = 0, transport = "auto") } }, scale = Scale.Small, icon = Icons.retour)
        }
        KText(t.settings("profils.phrases.${set.profile.ordinal}"), KnStyle.body(16f), Modifier.padding(top = 12.dp), p.textSecond)
        Glazing(state.picture, state.host.name, Modifier.padding(top = 16.dp).fillMaxWidth().height(if (wide) 260.dp else 168.dp))
        EffectRows(state, now, Modifier.padding(top = 18.dp))
    }
}

@Composable
private fun Profiles(state: HostSettingsState, actions: HostSettingsActions, columns: Int) {
    val t = texts()
    val p = LocalCristal.current
    val set = state.host.settings
    val specs = remember(state.host, state.screen, state.decoders, state.hdr) { Profile.entries.map { if (it == Profile.AUTO && set.autoResult == null) null else planned(state, set.apply(it)) } }
    Column(Modifier.ground(p.surface, CutShape(14.dp), p.line).clip(CutShape(14.dp)).semantics { contentDescription = t.settings("profils.titre") }) {
        Profile.entries.chunked(columns).forEach { row ->
            Row {
                row.forEach { v ->
                    val on = set.profile == v
                    val s = specs[v.ordinal]
                    val lines = if (s == null) listOf("", t.settings("profils.aTester")) else listOf("${codecName(s.codec)} · ${s.mbps} Mbit/s", t.settings("value.couleurs." + if (state.hdr.on(set.hdr)) 2 else if (s.fullColour) 1 else 0) + " · " + t.settings("value.transport." + if (s.reliable) 1 else 0))
                    Pressable({ actions.pick(v) }, Modifier.weight(1f), role = Role.RadioButton, selected = on, align = Alignment.TopStart, focus = FocusLook(12.dp, (-3).dp), label = t.settings("profils.noms.${v.ordinal}") + ", " + t.settings("profils.phrases.${v.ordinal}") + " " + lines.filter { it.isNotEmpty() }.joinToString(", ")) { press ->
                        Column(Modifier.heightIn(min = 92.dp).fillMaxWidth().ground(if (on) p.band else press.wash(p), CutShape(0.dp)).drawBehind {
                            val w = 1.dp.toPx()
                            if (v.ordinal >= columns) drawRect(p.line, size = Size(size.width, w))
                            if (v.ordinal % columns > 0) drawRect(p.line, size = Size(w, size.height))
                            // Le profil pris : un coin de cristal ; personnalisé : un simple trait, il n'est plus tout à fait lui.
                            if (on && !set.custom) { val c = 34.dp.toPx(); val k = Path().apply { moveTo(size.width, size.height - c); lineTo(size.width, size.height); lineTo(size.width - c, size.height); close() }; drawPath(k, Brush.linearGradient(listOf(p.accent, p.fill), Offset(size.width - c, size.height - c), Offset(size.width, size.height))) }
                            else if (on) drawRect(p.accent, Offset(0f, size.height - 2.dp.toPx()), Size(size.width, 2.dp.toPx()))
                        }.padding(horizontal = 14.dp, vertical = 11.dp)) {
                            KText(t.settings("profils.noms.${v.ordinal}"), KnStyle(false, 660, 120f, 18f, 1.1f), spoken = "")
                            Spacer(Modifier.weight(1f, fill = false).height(14.dp))
                            for (l in lines) KText(l, KnStyle(true, 400, 100f, 12f, 1.55f, -0.02f), color = p.textSecond, maxLines = 1, spoken = "", fit = true)
                        }
                    }
                }
            }
        }
    }
}

internal fun codecName(k: String) = when (k) { "hevc" -> "HEVC"; "h264" -> "H.264"; "av1" -> "AV1"; "pyrowave" -> "PyroWave"; else -> k.uppercase() }

internal fun effects(state: HostSettingsState, now: Planned): Effects {
    val s = state.screen.current
    return Effects.of(now.codec, now.mbps, now.width, now.height, now.hz, now.fullColour, now.reliable, state.pyrowave.link == PyroWaveLink.CABLE, null, now.width.toLong() * now.height < s.width.toLong() * s.height * 0.8)
}

@Composable
private fun EffectRows(state: HostSettingsState, now: Planned, modifier: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    val e = effects(state, now)
    Column(modifier) {
        KText(t.settings("effets.titre"), KnStyle(false, 620, 106f, 16.5f, 1.25f), title = true)
        EffectRow(t.settings("effets.net"), t.settings("effets.netT.${e.sharp - 1}"), t.settings("effets.rang", "a" to "${e.sharp}"), first = true) { Facets(e.sharp) }
        EffectRow(t.settings("effets.delai"), t.settings("effets.delaiT.${e.delayText}"), t.settings("effets.rang", "a" to "${e.delay}")) { Facets(e.delay, warn = e.tooMuch) }
        EffectRow(t.settings("effets.debit"), t.settings("effets.debitT.${e.rateText}"), "${now.mbps} Mbit/s") {
            val part = (now.mbps / (max(now.mbps, 100) * 1.12f)).coerceIn(0f, 1f)
            Spacer(Modifier.fillMaxWidth().height(12.dp).clip(CutShape(3.dp)).drawBehind { drawRect(p.line); drawRect(if (e.tooMuch) p.warn else p.accent, size = Size(size.width * part, size.height)) })
        }
    }
}

@Composable
private fun EffectRow(name: String, text: String, said: String, first: Boolean = false, mark: @Composable () -> Unit) {
    val p = LocalCristal.current
    Row(Modifier.fillMaxWidth().padding(top = if (first) 10.dp else 12.dp).drawBehind { if (!first) drawRect(p.line, Offset(0f, 0f), Size(size.width, 1.dp.toPx())) }.padding(top = if (first) 0.dp else 12.dp).semantics(mergeDescendants = true) { }) {
        KText(name, KnStyle.body(15f, 600), Modifier.width(86.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.5f)), spoken = "$name, $said")
        Column(Modifier.weight(1f), Arrangement.spacedBy(6.dp)) { Box(Modifier.padding(top = 5.dp)) { mark() }; KText(text, KnStyle.body(14.5f, leading = 1.34f), color = p.textSecond) }
    }
}

/** Un rang de 1 à 5, en facettes penchées à 45°. */
@Composable
internal fun Facets(n: Int, warn: Boolean = false, height: Dp = 12.dp) {
    val p = LocalCristal.current
    val facet = remember { Path() }
    Spacer(Modifier.size(height * 11.4f, height).drawBehind {
        val h = size.height
        for (i in 0 until 5) {
            val x = i * h * 2.17f
            facet.reset(); facet.moveTo(x + h, 0f); facet.lineTo(x + h * 2.67f, 0f); facet.lineTo(x + h * 1.67f, h); facet.lineTo(x, h); facet.close()
            drawPath(facet, if (i < n) (if (warn) p.warn else p.accent) else p.line)
        }
    })
}

// Dernière session

@Composable
internal fun lastShort(last: LastSession) = String.format(LocalConfiguration.current.locales[0], "%.1f ms", last.median)

/** La médiane en grand, la règle des images, ce qui a été transmis. */
@Composable
internal fun LastSessionView(last: LastSession, now: Long) {
    val t = texts()
    val p = LocalCristal.current
    val locale = LocalConfiguration.current.locales[0]
    fun ms(v: Double) = String.format(locale, "%.1f", v)
    Column {
        KText(listOf(lasted(last.seconds), moment(last.at, now)).joinToString(" · "), KnStyle.body(15f), color = p.muted)
        Row(Modifier.padding(top = 8.dp)) {
            KText(ms(last.median), KnStyle.mono(30f, leading = 1.2f), Modifier.alignByBaseline())
            KText("ms", KnStyle.mono(15f), Modifier.alignByBaseline().padding(start = 10.dp), p.muted)
            KText(stringResource(R.string.last_median), KnStyle.body(15f), Modifier.alignByBaseline().padding(start = 12.dp), p.muted)
        }
        Ruler(last.median, last.p95, Modifier.padding(top = 10.dp))
        KText(stringResource(R.string.last_p95, ms(last.p95)) + " " + t.settings("lastSession.1"), KnStyle.body(15f), Modifier.padding(top = 10.dp), p.muted)
        val sent = listOfNotNull(
            if (last.width > 0 && last.height > 0) "${last.width} × ${last.height}" else null, last.refresh.takeIf { it > 0 }?.let { "$it Hz" }, last.codec?.let(::codecName), "HDR".takeIf { last.hdr },
            last.mbps.takeIf { it > 0 }?.let { "$it Mbit/s" }, last.route?.let { stringResource(R.string.stats_path, Core.routeLabel(RouteTransport.parse(it))) },
        )
        if (sent.isNotEmpty()) KText(sent.joinToString(" · "), KnStyle.body(15f), Modifier.padding(top = 6.dp), p.textSecond)
    }
}

/** La latence lue contre la durée d'une image à 120 et 60 Hz ; la bande va de la médiane au 95e centile. */
@Composable
private fun Ruler(median: Double, p95: Double, modifier: Modifier) {
    val p = LocalCristal.current
    val end = max(20.0, kotlin.math.ceil(max(median, p95) * 1.25 / 10) * 10)
    fun at(ms: Double) = (ms / end).coerceIn(0.0, 1.0).toFloat()
    val s = KnStyle.mono(12.5f, tracking = -0.04f)
    Column(modifier.fillMaxWidth()) {
        androidx.compose.ui.layout.Layout({ KText("120 Hz", s, color = p.muted, spoken = ""); KText("60 Hz", s, color = p.muted, spoken = "") }, Modifier.fillMaxWidth()) { all, c ->
            val q = all.map { it.measure(c.copy(minWidth = 0)) }
            layout(c.maxWidth, q[0].height) { q.forEachIndexed { i, x -> x.place((c.maxWidth * at(1000.0 / (120 - 60 * i)) - x.width / 2f).toInt().coerceIn(0, c.maxWidth - x.width), 0) } }
        }
        Spacer(Modifier.fillMaxWidth().height(26.dp).drawBehind {
            val y = size.height / 2
            val h = 5.dp.toPx()
            drawRect(p.lineStrong, Offset(0f, y - 0.75.dp.toPx()), Size(size.width, 1.5.dp.toPx()))
            for (hz in listOf(120.0, 60.0)) drawRect(p.muted, Offset(size.width * at(1000 / hz), y - 6.dp.toPx()), Size(1.dp.toPx(), 12.dp.toPx()))
            drawRect(p.accent.copy(alpha = 0.55f), Offset(size.width * at(median), y - h), Size(max(4.dp.toPx(), size.width * (at(p95) - at(median))), 2 * h))
            drawRect(p.text, Offset(size.width * at(median) - 1.5.dp.toPx(), 2.dp.toPx()), Size(3.dp.toPx(), size.height - 4.dp.toPx()))
        })
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) { KText("0", s, color = p.muted, spoken = ""); KText("%.0f ms".format(end), s, color = p.muted, spoken = "") }
    }
}

// Réveil

/** L'adresse apprise de l'ordinateur ; à la main, pour une Station qui ne la donne pas. */
@Composable
internal fun WakeAddress(host: Host, actions: HostSettingsActions) {
    val t = texts()
    val p = LocalCristal.current
    var mac by remember(host.id) { mutableStateOf(host.mac ?: "") }
    var manual by remember(host.id) { mutableStateOf(host.mac != null) }
    var wrong by remember(host.id) { mutableStateOf(false) }
    val target = host.wakeTargets.firstOrNull()
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (target != null) KText(target.mac.uppercase(), KnStyle.mono(14f), color = p.textSecond) else KText(stringResource(R.string.settings_wake_none), KnStyle.body(15f), color = p.muted)
        if (!manual) KButton(stringResource(R.string.settings_mac_enter), { manual = true }, scale = Scale.Small)
        else {
            KText(stringResource(R.string.settings_mac_help), KnStyle.body(14.5f), color = p.muted)
            KField(mac, { mac = it.uppercase(); wrong = false }, Modifier.fillMaxWidth(), title = stringResource(R.string.settings_mac), mono = true, error = if (wrong) stringResource(R.string.settings_mac_invalid) else null)
            KButton(stringResource(R.string.add_save), {
                // Vide : l'adresse saisie est retirée. Sinon, lue par le cœur : une adresse qui ne vaut rien n'est pas gardée.
                if (mac.isBlank()) actions.saveMac(null) else Native.wakeParseMac(mac).let { if (it == null) wrong = true else { mac = it; actions.saveMac(it) } }
            }, scale = Scale.Small)
        }
    }
}

/** Une fiche : nom à gauche, valeur à droite, un trait entre deux. */
@Composable
internal fun Facts(rows: List<Triple<String, String, Boolean>>, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    Column(modifier.fillMaxWidth()) {
        rows.forEachIndexed { i, (k, v, mono) ->
            Row(Modifier.fillMaxWidth().heightIn(min = 46.dp).drawBehind { if (i > 0) drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                KText(k, KnStyle.body(15f), color = p.muted)
                KText(v, if (mono) KnStyle.mono(14f, tracking = -0.03f) else KnStyle.body(15.5f), Modifier.weight(1f), align = 1)
            }
        }
    }
}
