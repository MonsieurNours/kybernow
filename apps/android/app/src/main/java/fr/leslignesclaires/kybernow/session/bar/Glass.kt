package fr.leslignesclaires.kybernow.session.bar

import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import kotlin.math.roundToInt

/*
 * La matière des commandes en session (docs/refonte-0.90/SESSION.md) : un verre d'encre, toujours sombre, lisible sur
 * n'importe quelle image. Les cotes se comptent en « em », comme les maquettes : 16 points au toucher, 26 à la télé.
 */

internal val LocalEm = staticCompositionLocalOf { 16f }

/** [this] fois la taille du texte, en points. */
internal val Float.em: Dp @Composable get() = (this * LocalEm.current).dp

/** Un écran bas (téléphone couché) : les panneaux se resserrent. */
internal val LocalLow = staticCompositionLocalOf { false }

/** « Image » à la télé : ses lignes se serrent pour que le plus utile tienne sans défiler. */
internal val LocalTight = staticCompositionLocalOf { false }

internal object Glass {
    /** L'appareil demande un contraste élevé : ni texte ni trait en demi-teinte. */
    var contrast by mutableStateOf(false)
    /** Les maquettes floutent l'image derrière ; Android ne sait pas flouter une vidéo sans la recopier. La même densité, sans le flou. */
    val pane = Color(0xE0090D12)
    val line get() = if (contrast) Color(0x99E3EDF0) else Color(0x26E3EDF0)
    val thin get() = if (contrast) Color(0x99E3EDF0) else Color(0x17E3EDF0)
    val light = Color(0x13E3EDF0)
    val middle = Color(0x24E3EDF0)
    val marker = Color(0x2BE3EDF0)
    val well = Color(0x57000000)
    val soft get() = if (contrast) text else Color(0xFFAEBCC4)
    val text = Color(0xFFE3EDF0)
    val second get() = if (contrast) text else Color(0xFFB4C2C9)
    val leave = Color(0xFFFF9A9A)
    val leaveFill = Color(0x21FF6B6B)
    /** Le focus d'une télé : un seul élément clair. */
    val focus = Color(0xFFF2F5F6)
    val ink = Color(0xFF05070A)
    val slab = Color(0xFF0C1117)
}

/** Les signes des commandes, ceux des maquettes. */
internal object Signs {
    const val image = Icons.displays
    const val sound = Icons.sound
    const val mute = "M4 9.5h3.5L12 5.5v13l-4.5-4H4zM16 9.5l5 5M21 9.5l-5 5"
    const val micOff = Icons.micro + "M4.5 20L19.5 4"
    const val camera = "M3 7h12v10H3zM15 10.5L21 7.5v9l-6-3"
    const val cameraOff = camera + "M4.5 20.5L18.5 3.5"
    const val controls = "M6 3.5l12.5 8.5l-5.5 1l-3 5.5z"
    const val share = "M6 14.5a2.5 2.5 0 1 0 0 -5a2.5 2.5 0 0 0 0 5zM17.5 8.5a2.5 2.5 0 1 0 0 -5a2.5 2.5 0 0 0 0 5zM17.5 20.5a2.5 2.5 0 1 0 0 -5a2.5 2.5 0 0 0 0 5zM8.2 10.9l7.1 -3.7M8.2 13.1l7.1 3.7"
    const val keyboard = "M2.5 6h19v12h-19zM6 9.5h1M9.7 9.5h1M13.3 9.5h1M17 9.5h1M6 12.5h1M9.7 12.5h1M13.3 12.5h1M17 12.5h1M8 15.5h8"
    const val leave = "M12 3.5v8M7 6.5a7.5 7.5 0 1 0 10 0"
    const val max = "M13 3L5.5 13.5H12L11 21l7.5 -10.5H12z"
    const val auto = "M4 20L15 9M17.5 3v5M15 5.5h5M19 12v3M17.5 13.5h3M9 3.5v3M7.5 5h3"
    const val pulse = "M3 12h4l2.5 -6l4 12l2.5 -6h5"
    const val now = "M4 12h12M11 6.5l5.5 5.5l-5.5 5.5M20 5v14"
    const val help = "M12 20a8 8 0 1 0 0 -16a8 8 0 0 0 0 16zM9.8 9.8a2.3 2.3 0 1 1 3.3 2.1c-.8 .4 -1.1 1 -1.1 1.8M12 16v.8"
    const val globe = "M12 20a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM4 12h16M12 4c5 5 5 11 0 16M12 4c-5 5-5 11 0 16"
    const val dot = "M12 17.5a5.5 5.5 0 1 0 0 -11a5.5 5.5 0 0 0 0 11z"
    const val erase = "M9 6h12v12H9l-6 -6zM12.5 9.5l5 5M17.5 9.5l-5 5"
}

/** L'encre d'une commande : à la télé, celle qui a le focus est claire, son texte devient sombre. */
internal val LocalInk = compositionLocalOf { false }
@Composable internal fun ink(normal: Color) = if (LocalInk.current) Glass.ink else normal

/** Une commande de la barre ou d'un panneau : au toucher, un fond léger sous le doigt ; à la télé, tout le fond s'éclaire. */
@Composable
internal fun Command(
    onClick: () -> Unit, modifier: Modifier = Modifier, radius: Dp = 8.dp, fill: Color = Color.Transparent, label: String? = null, enabled: Boolean = true, selected: Boolean? = null,
    role: Role = Role.Button, chamfer: Dp = 0.dp, line: Color = Color.Unspecified, onFocus: ((Boolean) -> Unit)? = null, onLong: (() -> Unit)? = null, content: @Composable () -> Unit,
) {
    val shape = CutShape(radius, chamfer)
    if (LocalTv.current) TvPressable(onClick, modifier, label = label, enabled = enabled, selected = selected, onFocus = onFocus, onLong = onLong) { f ->
        Box(Modifier.ground(if (f) Glass.focus else fill, shape, if (f) Color.Unspecified else line), Alignment.Center, propagateMinConstraints = true) {
            androidx.compose.runtime.CompositionLocalProvider(LocalInk provides f, content = content)
        }
    } else Pressable(onClick, modifier, enabled, role, label, FocusLook(radius, (-3).dp), selected = selected, onLongClick = onLong) { s ->
        Box(Modifier.ground(if (s.pressed) Glass.middle else if (s.hover && fill == Color.Transparent) Glass.light else fill, shape, line), Alignment.Center, propagateMinConstraints = true) { content() }
    }
}

/** « Image » et ce qu'il vaut, sur deux lignes. */
@Composable
internal fun Two(title: String, state: String, modifier: Modifier = Modifier, mono: Boolean = false, live: Boolean = false, balance: Boolean = false, names: Boolean = false) {
    val e = LocalEm.current
    Column(modifier) {
        KText(title, KnStyle.body(e, 600, if (balance) 1.1f else 1.22f), color = ink(Glass.text), wrap = if (balance || names) Wrap.Balance else Wrap.Plain, maxLines = if (balance || names) Int.MAX_VALUE else 1, shaded = false, fit = !balance && !names)
        if (state.isNotEmpty()) KText(state, if (mono) KnStyle.mono(e * 0.8f, leading = 1.22f, tracking = -0.035f) else KnStyle.body(e * 0.87f, if (live) 600 else 400, 1.22f), color = ink(if (live) Glass.text else Glass.soft), wrap = if (mono) Wrap.Plain else Wrap.Balance, maxLines = if (mono) 1 else 2, shaded = false, fit = true)
    }
}

@Composable internal fun Sign(icon: String, side: Float = 1.42f, color: Color = Glass.soft, modifier: Modifier = Modifier, filled: Boolean = false) = Picto(icon, side.em, modifier, ink(color), filled)

/** Une ligne d'un panneau : son nom, sa phrase, sa commande. [under] : la commande passe dessous, sur toute la largeur. */
@Composable
internal fun Line(title: String, help: String = "", under: Boolean = false, first: Boolean = false, warn: Boolean = false, off: Boolean = false, helpFirst: Boolean = true, control: @Composable () -> Unit = {}) {
    val e = LocalEm.current
    val tv = LocalTv.current
    val rule = if (first) Modifier else Modifier.drawBehind { drawRect(Glass.thin, size = Size(size.width, 1.dp.toPx())) }
    val words = @Composable { m: Modifier ->
        Column(m) {
            KText(title, KnStyle.body(e, 560, 1.35f), color = if (off) Glass.soft else Glass.text, shaded = false)
            if (help.isNotEmpty()) KText(help, KnStyle.body(e * 0.9f, leading = 1.32f), Modifier.padding(top = 0.1f.em), color = if (warn) LocalCristal.current.warn else Glass.soft, wrap = Wrap.Pretty, shaded = false)
        }
    }
    val low = LocalLow.current
    val tight = LocalTight.current
    if (under) Column(rule.fillMaxWidth().padding(top = (if (low) 0.2f else if (tight) 0f else if (tv) 0.25f else 0.5f).em, bottom = (if (low) 0.4f else if (tight) 0.3f else if (tv) 0.25f else 0.5f).em), Arrangement.spacedBy(0.35f.em)) { words(Modifier); control() }
    else Row(rule.fillMaxWidth().heightIn(min = if (tight) 66.dp else if (tv) 74.dp else if (low) 44.dp else 52.dp).padding(vertical = (if (low || tight) 0f else if (tv) 0.25f else 0.3f).em), Arrangement.spacedBy(1f.em), Alignment.CenterVertically) { words(Modifier.weight(1f)); control() }
}

/** Un interrupteur. Sa ligne entière se touche. */
@Composable
internal fun Switch(title: String, on: Boolean, help: String = "", first: Boolean = false, enabled: Boolean = true, warn: Boolean = false, change: (Boolean) -> Unit) {
    val p = LocalCristal.current
    val tv = LocalTv.current
    val face = @Composable { focused: Boolean ->
        Box((if (tv) Modifier.size(84.dp, 62.dp) else Modifier.size(48.dp, 44.dp)).alpha(if (enabled) 1f else 0.45f).semantics { contentDescription = title }.drawBehind {
            val y = 9.dp.toPx()
            val h = (if (tv) 44 else 26).dp.toPx()
            val r = CornerRadius((if (tv) 11 else 7).dp.toPx())
            if (focused) drawRoundRect(Glass.focus, Offset(-4.dp.toPx(), -4.dp.toPx()), Size(size.width + 8.dp.toPx(), size.height + 8.dp.toPx()), CornerRadius(18.dp.toPx()), androidx.compose.ui.graphics.drawscope.Stroke(4.dp.toPx()))
            if (on) drawRoundRect(p.fill, Offset(1.dp.toPx(), y), Size(size.width - 2.dp.toPx(), h), r) else {
                drawRoundRect(Glass.well, Offset(1.dp.toPx(), y), Size(size.width - 2.dp.toPx(), h), r)
                val w = 1.5.dp.toPx()
                drawRoundRect(Color(0xFF8A99A3), Offset(1.dp.toPx() + w / 2, y + w / 2), Size(size.width - 2.dp.toPx() - w, h - w), CornerRadius(r.x - w / 2), androidx.compose.ui.graphics.drawscope.Stroke(w))
            }
            val k = (if (tv) 30 else 18).dp.toPx()
            val x = (if (tv) (if (on) 45 else 8) else if (on) 25 else 5).dp.toPx()
            drawRoundRect(if (on) p.onFill else Glass.soft, Offset(x, (if (tv) 16 else 13).dp.toPx()), Size(k, k), CornerRadius((if (tv) 7 else 4).dp.toPx()))
        })
    }
    Line(title, help, first = first, off = !enabled, warn = warn) {
        if (tv) TvPressable({ change(!on) }, enabled = enabled, selected = on, label = title) { f -> face(f) }
        else Pressable({ change(!on) }, enabled = enabled, role = Role.Switch, label = title, selected = on, focus = FocusLook(9.dp, (-1).dp)) { face(false) }
    }
}

/** Un choix parmi quelques-uns, sur une ligne ; ceux qui n'y tiennent pas passent dessous. [off] : visible mais impossible. */
@Composable
internal fun <T> Segments(label: String, options: List<Pair<T, String>>, chosen: T?, off: (T) -> Boolean = { false }, wide: Boolean = true, choose: (T) -> Unit) {
    val e = LocalEm.current
    val tv = LocalTv.current
    val p = LocalCristal.current
    val h = if (LocalTight.current) 56.dp else if (tv) 62.dp else 44.dp
    Flex(Modifier.semantics { contentDescription = label }.ground(Glass.well, CutShape(7.dp), Glass.line).then(if (wide) Modifier.fillMaxWidth() else Modifier), h, wide) {
        for ((v, name) in options) {
            val on = v == chosen
            val no = off(v)
            Command({ if (!no) choose(v) }, radius = if (tv) 9.dp else 7.dp, fill = if (on) Glass.marker else Color.Transparent, selected = on, role = Role.RadioButton) {
                Box(Modifier.padding(horizontal = if (tv) 0.82f.em else 0.4f.em), Alignment.Center) {
                    KText(name, KnStyle.body(e * 0.94f, 550, 1.35f), Modifier.drawBehind { if (no) drawRect(Color(0xFF7C8A94), Offset(0f, size.height / 2), Size(size.width, 1.dp.toPx())) }, ink(if (no) Color(0xFF7C8A94) else if (on) Color.White else Glass.soft), maxLines = 1, shaded = false, fit = true)
                }
                val line = ink(p.accent)
                if (on) Box(Modifier.drawBehind {
                    val pad = (0.82f * e).dp.toPx()
                    val t = (if (tv) 3 else 2).dp.toPx()
                    drawRect(line, Offset(pad, size.height - (if (tv) 7 else 5).dp.toPx() - t), Size(size.width - 2 * pad, t))
                })
            }
        }
    }
}

/** Des cases qui se partagent la largeur selon leur texte, comme des boîtes flexibles, et passent à la ligne. */
@Composable
internal fun Flex(modifier: Modifier, height: Dp, stretch: Boolean, content: @Composable () -> Unit) = androidx.compose.ui.layout.Layout(content, modifier) { all, c ->
    val h = height.roundToPx()
    val least = 44.dp.roundToPx()
    val max = if (c.hasBoundedWidth) c.maxWidth else Int.MAX_VALUE
    val widths = all.map { it.maxIntrinsicWidth(h).coerceAtLeast(least) }
    val rows = ArrayList<List<Int>>()
    var row = ArrayList<Int>()
    var sum = 0
    widths.forEachIndexed { i, w -> if (row.isNotEmpty() && sum + w > max) { rows += row; row = ArrayList(); sum = 0 }; row += i; sum += w }
    rows += row
    val width = if (stretch && c.hasBoundedWidth) c.maxWidth else rows.maxOf { r -> r.sumOf { widths[it] } }.coerceIn(c.minWidth, max)
    val placed = rows.map { r ->
        val more = if (stretch) (width - r.sumOf { widths[it] }) / r.size.toFloat() else 0f
        var x = 0f
        r.map { i -> val a = x; x += widths[i] + more; a.roundToInt() to all[i].measure(androidx.compose.ui.unit.Constraints.fixed((x.roundToInt() - a.roundToInt()).coerceAtLeast(0), h)) }
    }
    layout(width, h * rows.size) { placed.forEachIndexed { y, r -> r.forEach { (x, q) -> q.place(x, y * h) } } }
}

/** Un bouton d'un panneau. */
@Composable
internal fun Act(title: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: String? = null, primary: Boolean = false, bare: Boolean = false, enabled: Boolean = true, small: Boolean = false, spoken: String? = null) {
    val e = LocalEm.current
    val p = LocalCristal.current
    Command(onClick, modifier.alpha(if (enabled) 1f else 0.5f), 6.dp, if (primary) p.fill else Color.Transparent, label = spoken, enabled = enabled, chamfer = if (primary) 9.dp else 0.dp, line = if (primary || bare) Color.Unspecified else Color(0x47E3EDF0)) {
        Row(Modifier.heightIn(min = if (LocalTv.current) 62.dp else 44.dp).padding(horizontal = (if (small) 0.85f else if (bare) 0.8f else 1.05f).em), Arrangement.spacedBy(0.5f.em, Alignment.CenterHorizontally), Alignment.CenterVertically) {
            if (icon != null) Sign(icon, 1.3f, if (primary) p.onFill else Glass.second, filled = icon == Signs.dot)
            KText(title, KnStyle.body(e * 0.97f, 600, 1.35f), color = ink(if (primary) p.onFill else if (bare) Glass.second else Glass.text), wrap = Wrap.Balance, align = 0, shaded = false)
        }
    }
}

@Composable
internal fun Heading(text: String, modifier: Modifier = Modifier) = KText(text, KnStyle(false, 620, 112f, LocalEm.current, 1.06f), modifier, Glass.text, title = true, shaded = false)

@Composable
internal fun Note(text: String, modifier: Modifier = Modifier, size: Float = 0.9f, color: Color = Glass.soft) = KText(text, KnStyle.body(LocalEm.current * size, leading = 1.32f), modifier, color, Wrap.Plain, shaded = false)

/** Une valeur qui se glisse au doigt ; à la télé, deux boutons. [log] : la course suit le logarithme. [step] : le pas de la télécommande et du lecteur d'écran. */
@Composable
internal fun Slider(label: String, value: Float, range: ClosedFloatingPointRange<Float>, step: Float, shown: String, modifier: Modifier = Modifier, enabled: Boolean = true, log: Boolean = false, done: () -> Unit = {}, change: (Float) -> Unit) {
    val e = LocalEm.current
    val p = LocalCristal.current
    val put by rememberUpdatedState { v: Float -> change(((v / step).roundToInt() * step).coerceIn(range)) }
    val end by rememberUpdatedState(done)
    val out = @Composable { KText(shown, KnStyle.mono(e * 0.84f, leading = 1.35f, tracking = -0.035f), Modifier.width((if (LocalTv.current) 7f else 5.6f).em).padding(end = if (LocalTv.current) 7.dp else 0.dp), Glass.text, align = 1, maxLines = 1, shaded = false) }
    if (LocalTv.current) return Row(modifier, Arrangement.spacedBy(0.5f.em), Alignment.CenterVertically) {
        for ((sign, d) in listOf("−" to -1, "+" to 1)) {
            if (d > 0) out()
            Command({ put(value + d * step); end() }, Modifier.size(62.dp), 7.dp, line = Glass.line, enabled = enabled, label = "$label $sign") { Box(contentAlignment = Alignment.Center) { KText(sign, KnStyle.body(e * 1.2f), color = ink(Glass.text), spoken = "", shaded = false) } }
        }
    }
    Row(modifier, Arrangement.spacedBy(0.8f.em), Alignment.CenterVertically) {
        // Un débit se règle finement en bas, à grands pas en haut : la course suit son logarithme.
        fun place(v: Float) = (if (log) kotlin.math.ln(v / range.start) / kotlin.math.ln(range.endInclusive / range.start) else (v - range.start) / (range.endInclusive - range.start)).coerceIn(0f, 1f)
        fun value(p: Float) = if (log) range.start * Math.pow((range.endInclusive / range.start).toDouble(), p.toDouble()).toFloat() else range.start + p * (range.endInclusive - range.start)
        val part = place(value)
        Box(
            Modifier.weight(1f).height(44.dp).alpha(if (enabled) 1f else 0.5f)
                .semantics { contentDescription = label; progressBarRangeInfo = ProgressBarRangeInfo(value, range); setProgress { v -> put(v); end(); true } }
                .pointerInput(enabled, range) {
                    if (!enabled) return@pointerInput
                    awaitEachGesture {
                        val d = awaitFirstDown()
                        val thumb = 18.dp.toPx()
                        fun at(x: Float) = put(value(((x - thumb / 2) / (size.width - thumb)).coerceIn(0f, 1f)))
                        at(d.position.x)
                        d.consume()
                        horizontalDrag(d.id) { at(it.position.x); it.consume() }
                        end()
                    }
                }
                .drawBehind {
                    val t = 4.dp.toPx()
                    val w = 18.dp.toPx()
                    val x = part * (size.width - w)
                    val r = CornerRadius(t / 2)
                    drawRoundRect(Color(0x40E3EDF0), Offset(0f, (size.height - t) / 2), Size(size.width, t), r)
                    drawRoundRect(p.accent, Offset(0f, (size.height - t) / 2), Size(x + w / 2, t), r)
                    drawRoundRect(Glass.focus, Offset(x, (size.height - 22.dp.toPx()) / 2), Size(w, 22.dp.toPx()), CornerRadius(4.dp.toPx()))
                },
        )
        out()
    }
}

/** Le titre d'un groupe d'effets : « S'applique tout de suite », « Relance l'image un instant ». */
@Composable
internal fun Effect(icon: String, text: String, first: Boolean = false) {
    val low = LocalLow.current
    val tight = LocalTight.current
    val rule = if (first || tight) Modifier else Modifier.padding(top = (if (low) 0f else 0.4f).em).drawBehind { drawRect(Glass.line, size = Size(size.width, 1.dp.toPx())) }
    Row(Modifier.fillMaxWidth().then(rule).padding(top = (if (low) (if (first) 0.25f else 0.45f) else if (tight) 0.41f else if (first) 0.5f else 0.7f).em, bottom = (if (low) 0f else 0.35f).em), Arrangement.spacedBy(0.5f.em), Alignment.CenterVertically) {
        Sign(icon, 1.15f)
        KText(text, KnStyle(false, 560, 112f, LocalEm.current * 0.9f, 1.35f), color = Glass.soft, title = true, shaded = false)
    }
}

/** Un trait lumineux le long du coin coupé, en haut à gauche d'une surface. */
internal fun Modifier.edge(cut: Dp) = drawBehind {
    val c = cut.toPx()
    drawLine(Color(0x4DE3EDF0), Offset(0f, c), Offset(c, 0f), 2.dp.toPx())
}

@Composable internal fun Gap(v: Float) = Spacer(Modifier.height(v.em))
