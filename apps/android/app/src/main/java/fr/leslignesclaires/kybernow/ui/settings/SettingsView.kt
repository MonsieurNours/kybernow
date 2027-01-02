package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.ui.platform.LocalDensity
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.platform.LocalInputModeManager
import fr.leslignesclaires.kybernow.ui.cristal.focusRing
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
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
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.ChoiceRow
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.Dot
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.IconButton
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KField
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Page
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.StateDot
import fr.leslignesclaires.kybernow.ui.cristal.ToggleFace
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.pageItem
import fr.leslignesclaires.kybernow.ui.cristal.texts
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt

/** Qui l'on règle : l'ordinateur (son bloc, son système), l'app, ou une console ([what] : ce que la télé écrit en titre) ; [back] : où mène le retour, l'accueil si nul. */
class Subject(val name: String, val under: String, val dot: Dot, val tint: KnTokens.Tint, val alive: Boolean, val card: Section?, val app: Boolean = false, val what: String? = null, val back: String? = null)

/**
 * Les réglages au toucher (docs/refonte-0.90/REGLAGES.md). Téléphone : la liste des rubriques, puis leur page. Tablette,
 * DeX, téléphone couché : les rubriques à gauche, la page à droite. [start] : la rubrique ouverte d'office.
 */
@Composable
fun SettingsView(subject: Subject, sections: List<Section>, onBack: () -> Unit, start: String? = null, foot: Triple<String, String, () -> Unit>? = null, query: String = "") = BoxWithConstraints(
    Modifier.fillMaxSize().drawBackground().windowInsetsPadding(WindowInsets.safeDrawing),
) {
    val wide = maxWidth >= 700.dp
    val all = sections + listOfNotNull(subject.card)
    var at by rememberSaveable { mutableStateOf(start) }
    var before by remember { mutableStateOf<String?>(null) }
    var asked by rememberSaveable { mutableStateOf(query) }
    val go = { id: String? -> sections.firstOrNull { it.id == id }?.open?.invoke() ?: run { before = at; at = id } }
    CompositionLocalProvider(LocalTablet provides wide, LocalPageWidth provides if (wide) (maxWidth.value - 372).coerceAtMost(922f) else maxWidth.value - 40) {
        if (wide) {
            val now = all.firstOrNull { it.id == at } ?: all.first()
            Row(Modifier.fillMaxSize()) {
                Rail(subject, sections, now.id, asked, { asked = it }, onBack, foot) { go(it); asked = "" }
                val order = all.map { it.id }
                Page(now.id, back = order.indexOf(now.id) < order.indexOf(before ?: now.id), modifier = Modifier.weight(1f).fillMaxHeight()) { id ->
                    val s = all.firstOrNull { it.id == id } ?: return@Page
                    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 36.dp).padding(top = 26.dp, bottom = 48.dp)) { SectionPage(s, subject) }
                }
            }
        } else {
            BackHandler(at != null) { go(null) }
            Page(at ?: LIST, back = at == null) { id ->
                val s = all.firstOrNull { it.id == id }
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 20.dp).padding(top = 8.dp, bottom = 40.dp)) {
                    if (s == null) List(subject, sections, asked, { asked = it }, onBack, foot) { go(it) }
                    else {
                        KButton(subject.name, { go(null) }, Modifier.offset(x = (-12).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f)
                        SectionPage(s, subject)
                    }
                }
            }
        }
    }
}
private const val LIST = "liste"

@Composable private fun Modifier.drawBackground(): Modifier { val c = LocalCristal.current.background; return drawBehind { drawRect(c) } }

/** Les deux moitiés, l'une pleine : celle de l'ordinateur en haut à gauche, celle de cet appareil en bas à droite. */
@Composable
internal fun HalfMark(side: Side, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val path = remember { Path() }
    Spacer(modifier.drawBehind {
        val s = size.width
        val r = s * 0.12f
        val w = s * 0.1f
        drawRoundRect(p.faint, Offset(w / 2, w / 2), Size(s - w, s - w), CornerRadius(r), Stroke(w))
        path.reset()
        if (side == Side.COMPUTER) { path.moveTo(0f, 0f); path.lineTo(s, 0f); path.lineTo(0f, s) } else { path.moveTo(s, s); path.lineTo(s, 0f); path.lineTo(0f, s) }
        path.close()
        drawPath(path, if (side == Side.COMPUTER) p.plaster else p.accent)
    })
}

@Composable
private fun sideName(side: Side, subject: Subject) = if (side == Side.COMPUTER) subject.name else thisDevice()

/** Le champ de recherche. */
@Composable
private fun Search(value: String, onValue: (String) -> Unit, prompt: String, modifier: Modifier, text: Float, height: androidx.compose.ui.unit.Dp) {
    val t = texts()
    KField(value, onValue, modifier, prompt = prompt, icon = Icons.chercher, text = text, height = height, trailing = if (value.isEmpty()) null else ({ IconButton(Icons.non, t.settings("effacer"), { onValue("") }, side = 40.dp) }))
}

/** Ce que la recherche a trouvé ; un toucher ouvre la rubrique. */
@Composable
private fun Found(query: String, sections: List<Section>, open: (String) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    val list = find(query, sections, t)
    KText(if (list.isEmpty()) t.settings("vide", "q" to query.trim()) else if (list.size == 1) t.settings("trouve1") else t.settings("trouves", "x" to "${list.size}"), KnStyle.body(15f), Modifier.padding(top = 12.dp, bottom = 6.dp), p.muted)
    list.forEach { (s, x) ->
        Pressable({ open(s.id) }, Modifier.fillMaxWidth(), align = Alignment.CenterStart, focus = FocusLook(8.dp, (-2).dp)) { press ->
            Column(Modifier.fillMaxWidth().ground(press.wash(p), CutShape(8.dp)).heightIn(min = 60.dp).padding(horizontal = 8.dp), Arrangement.Center) {
                KText(x.label, KnStyle.body(16.5f, 560))
                KText(s.title, KnStyle.body(14.5f), color = p.muted)
            }
        }
    }
}

// Téléphone : la liste

@Composable
private fun List(subject: Subject, sections: List<Section>, query: String, onQuery: (String) -> Unit, onBack: () -> Unit, foot: Triple<String, String, () -> Unit>?, open: (String) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    KButton(subject.back ?: t.settings("retour"), onBack, Modifier.offset(x = (-12).dp), kind = Kind.Bare, icon = Icons.retour, iconText = 13.8f)
    Who(subject, 78.dp, 25f, 15.5f, Modifier.padding(top = if (subject.app) 16.dp else 6.dp)) { subject.card?.let { open(it.id) } }
    Search(query, onQuery, t.settings("cherche"), Modifier.padding(top = if (subject.app) 21.dp else 6.dp).fillMaxWidth(), 17f, 48.dp)
    if (query.isNotBlank()) Found(query, sections, open)
    else Column(Modifier.semantics { paneTitle = t.settings("rubriques") }) {
        sections.groupBy { it.side }.forEach { (side, list) ->
            if (side != Side.APP) {
                Row(Modifier.padding(top = 20.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) { HalfMark(side, Modifier.size(20.dp)); KText(sideName(side, subject), KnStyle(false, 620, 112f, 19f, 1.06f), title = true) }
                KText(t.settings(if (side == Side.COMPUTER) "vautPc" else "vautMoi"), KnStyle.body(15f), Modifier.padding(top = 4.dp, bottom = 4.dp), p.muted)
            } else Spacer(Modifier.height(10.dp))
            list.forEachIndexed { i, s ->
                Pressable({ open(s.id) }, Modifier.fillMaxWidth(), align = Alignment.CenterStart, focus = FocusLook(8.dp, (-2).dp), label = s.title + (s.lock?.let { ", " + it.title } ?: "")) { press ->
                    Row(Modifier.fillMaxWidth().ground(press.wash(p), CutShape(0.dp)).drawBehind { drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.heightIn(min = 55.dp).padding(horizontal = 2.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) {
                        Picto(s.icon, 27.7.dp, color = p.muted)
                        KText(s.title, KnStyle.body(17f, 550), Modifier.weight(1f), spoken = "")
                        Picto(if (s.lock != null) Icons.cadenas else Icons.suite, if (s.lock != null) 20.dp else 27.7.dp, color = p.faint)
                    }
                }
            }
        }
        if (foot != null) Foot(foot, Modifier.padding(top = 30.dp))
    }
}

@Composable
private fun Foot(foot: Triple<String, String, () -> Unit>, modifier: Modifier) {
    val p = LocalCristal.current
    Pressable(foot.third, modifier.fillMaxWidth(), align = Alignment.CenterStart, focus = FocusLook(8.dp, (-2).dp)) { press ->
        Row(Modifier.fillMaxWidth().ground(press.wash(p), CutShape(0.dp)).drawBehind { drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }.heightIn(min = 64.dp).padding(horizontal = 4.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            Picto(Icons.security, 22.dp, color = p.muted)
            Column(Modifier.weight(1f)) { KText(foot.first, KnStyle.body(15.5f, 550), color = p.textSecond); KText(foot.second, KnStyle.body(14f), color = p.muted) }
            Picto(Icons.lien, 18.dp, color = p.faint)
        }
    }
}

@Composable
private fun Who(subject: Subject, side: androidx.compose.ui.unit.Dp, name: Float, under: Float, modifier: Modifier, open: () -> Unit) {
    val p = LocalCristal.current
    val body = @Composable { fill: Modifier ->
        Row(fill.fillMaxWidth().padding(vertical = 4.dp), Arrangement.spacedBy((side.value * 0.155f).dp), Alignment.CenterVertically) {
            // La marque de l'app occupe la place d'un bloc plus petit, au milieu.
            if (subject.app) Box(Modifier.size(side * 0.62f), Alignment.CenterEnd) { Mark(side * 0.485f) } else MiniBlock(side, tint = subject.tint, alive = subject.alive)
            Column(Modifier.weight(1f)) {
                KText(subject.name, KnStyle(false, 640, 110f, name, 1.2f))
                if (subject.under.isNotEmpty()) Row(Modifier.padding(top = 1.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) { if (!subject.app) StateDot(subject.dot, under); KText(subject.under, KnStyle.body(under, leading = 1.35f), color = p.muted) }
            }
            if (subject.card != null) Picto(Icons.suite, 17.2.dp, color = p.faint)
        }
    }
    if (subject.card == null) body(modifier) else Pressable(open, modifier.fillMaxWidth(), align = Alignment.CenterStart, focus = FocusLook(9.dp, 2.dp)) { body(Modifier) }
}

// Tablette : les rubriques à gauche

@Composable
private fun Rail(subject: Subject, sections: List<Section>, at: String, query: String, onQuery: (String) -> Unit, onBack: () -> Unit, foot: Triple<String, String, () -> Unit>?, open: (String) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    Column(Modifier.width(300.dp).fillMaxHeight().drawBehind { drawRect(p.line, Offset(size.width - 1.dp.toPx(), 0f), Size(1.dp.toPx(), size.height)) }.verticalScroll(rememberScrollState()).imePadding().padding(start = 14.dp, end = 15.dp, top = 18.dp, bottom = 14.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
            IconButton(Icons.retour, subject.back ?: t.settings("retour"), onBack, text = 18f)
            Search(query, onQuery, t.settings("chercheC"), Modifier.weight(1f), 15f, 44.dp)
        }
        Who(subject, 48.dp, 18f, 14f, Modifier.padding(horizontal = 6.dp, vertical = 4.dp)) { subject.card?.let { open(it.id) } }
        if (query.isNotBlank()) return@Column Found(query, sections, open)
        sections.groupBy { it.side }.forEach { (side, list) ->
            if (side != Side.APP) Row(Modifier.padding(top = 4.dp).heightIn(min = 32.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(9.dp), Alignment.CenterVertically) { HalfMark(side, Modifier.size(16.dp)); KText(sideName(side, subject), KnStyle(false, 620, 104f, 14f, 1.06f), color = p.muted, title = true) }
            list.forEach { s ->
                val on = s.id == at
                Pressable({ open(s.id) }, Modifier.fillMaxWidth(), align = Alignment.CenterStart, focus = FocusLook(9.dp, (-2).dp), selected = on, role = Role.Tab, label = s.title + (s.lock?.let { ", " + it.title } ?: "")) { press ->
                    Row(Modifier.fillMaxWidth().ground(if (on) p.choiceActive else press.wash(p), CutShape(9.dp), if (on) p.line else androidx.compose.ui.graphics.Color.Unspecified).heightIn(min = 44.dp).padding(horizontal = 12.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) {
                        Picto(s.icon, 23.8.dp, color = if (on) p.accent else p.muted)
                        KText(s.title, KnStyle.body(15.5f, 550), Modifier.weight(1f), if (on) p.text else p.textSecond, spoken = "")
                        if (s.lock != null) Picto(Icons.cadenas, 16.dp, color = p.faint)
                    }
                }
            }
        }
        if (foot != null) Foot(foot, Modifier.padding(top = 18.dp))
    }
}

// Une page

@Composable
private fun SectionPage(s: Section, subject: Subject) {
    // Tablette debout, grands textes : le titre garde sa ligne, à qui la page vaut se lit dans la liste.
    val roomy = LocalTablet.current && LocalPageWidth.current / LocalDensity.current.fontScale >= 600
    val t = texts()
    val p = LocalCristal.current
    val wide = LocalTablet.current
    Column(Modifier.widthIn(max = 922.dp).fillMaxWidth().semantics { paneTitle = s.title }) {
        Row(Modifier.fillMaxWidth().pageItem(0), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
            KText(s.title, KnStyle(false, 640, 125f, if (wide) 36f else 32f, if (wide) 1.22f else 1.375f, -0.02f), Modifier.weight(1f).offset(x = (-0.6).dp, y = if (wide) 0.dp else 2.dp), wrap = Wrap.Balance, title = true)
            if (roomy && s.side != Side.CARD) Row(horizontalArrangement = Arrangement.spacedBy(9.dp), verticalAlignment = Alignment.CenterVertically) {
                if (s.side != Side.APP) HalfMark(s.side, Modifier.size(18.dp))
                KText(if (s.side == Side.COMPUTER) t.settings("tousApp") else if (s.side == Side.APP) t.settings("vautApp") else t.settings("seulMoi", "lemoi" to thisDevice(true)), KnStyle.body(14.5f), color = p.muted)
            }
        }
        if (s.help.isNotEmpty()) KText(s.help, KnStyle.body(16f), Modifier.padding(top = 5.dp).pageItem(1), p.muted, Wrap.Plain)
        if (s.lock == null && s.frozen.isNotEmpty()) KText(s.frozen, KnStyle.body(16f), Modifier.padding(top = 10.dp).pageItem(1), p.warn, Wrap.Plain)
        Spacer(Modifier.height(18.dp))
        if (s.lock != null) return@Column LockView(s.lock)
        s.lead?.let { Box(Modifier.pageItem(2)) { it() } }
        var n = 3
        s.groups.forEach { g ->
            if (g.title != null) KText(g.title, KnStyle(false, 640, 125f, 18f, 1.06f), Modifier.padding(top = 30.dp).fillMaxWidth().drawBehind { drawRect(p.lineStrong, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(bottom = 11.dp).pageItem(n++), title = true)
            g.settings.forEachIndexed { i, x -> SettingRow(x, i == 0, Modifier.pageItem(n++)) }
        }
    }
}

@Composable
private fun LockView(l: Lock) {
    val p = LocalCristal.current
    Column(Modifier.fillMaxWidth().padding(top = 8.dp), Arrangement.spacedBy(10.dp)) {
        Picto(Icons.cadenas, 30.dp, color = p.accent)
        KText(l.title, KnStyle(false, 640, 112f, 21f, 1.2f), title = true)
        KText(l.text, KnStyle.body(16f), Modifier.widthIn(max = 560.dp), p.muted)
        l.act?.let { KButton(it.first, it.second, Modifier.padding(top = 6.dp), kind = Kind.Primary) }
    }
}

/** Une ligne : le nom, l'aide, ce que la valeur veut dire ; la commande à droite s'il y a la place, sinon dessous. */
@Composable
internal fun SettingRow(x: Setting, first: Boolean, modifier: Modifier = Modifier) {
    val t = texts()
    val p = LocalCristal.current
    val wide = LocalTablet.current
    val c = x.control
    val quiet = x.label.isEmpty() && x.help.isEmpty()
    val words = @Composable { m: Modifier ->
        if (!quiet)
        Column(m, Arrangement.spacedBy(4.dp)) {
            if (x.label.isNotEmpty()) KText(x.label, KnStyle(false, 620, 106f, 16.5f, 1.25f), wrap = Wrap.Plain, title = true)
            if (x.help.isNotEmpty()) KText(x.help, KnStyle.body(15f, leading = 1.38f), color = p.muted, wrap = Wrap.Plain)
            if (x.later) Row(Modifier.padding(top = 2.dp), Arrangement.spacedBy(7.dp), Alignment.CenterVertically) { Picto(Icons.horloge, 17.2.dp, color = p.accent); KText(t.settings("prochaine"), KnStyle.body(14f, leading = 1.38f), color = p.textSecond) }
        }
    }
    val said = @Composable { if (x.said.isNotEmpty()) KText(x.said, KnStyle.body(15f, leading = 1.38f), Modifier.padding(top = 10.dp), if (x.warn) p.warn else p.textSecond) }
    val line = if (first) Modifier else Modifier.drawBehind { drawRect(p.line, size = Size(size.width, 1.dp.toPx())) }
    val box = modifier.fillMaxWidth().then(line).padding(top = if (quiet && first) 0.dp else 14.dp, bottom = 14.dp)
    // Un interrupteur : toute la ligne se touche.
    if (c is Control.Switch) return Pressable({ c.go(!c.on) }, box, x.enabled, Role.Switch, x.label, FocusLook(8.dp, 2.dp), Alignment.CenterStart, selected = c.on) {
        Column(Modifier.fillMaxWidth()) {
            Row(Modifier.fillMaxWidth().alpha(if (x.enabled) 1f else 0.6f), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) { words(Modifier.weight(1f)); ToggleFace(c.on, x.enabled) }
            said()
        }
    }
    val beside = c is Control.Button && c.more == null && (wide || x.id == "testreseau") || c is Control.Fact || wide && c is Control.Choice && !c.list && widths(c, false).sum() + 6 < LocalPageWidth.current * 0.52f
    if (beside) Column(box) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(16.dp), Alignment.CenterVertically) { words(Modifier.weight(1f)); ControlView(x, c, stretch = false) }
        said()
    } else Column(box) { words(Modifier); Box(Modifier.padding(top = if (quiet) 0.dp else if (c is Control.Button && !wide) 8.dp else 10.dp).fillMaxWidth()) { ControlView(x, c, stretch = !wide || c !is Control.Choice) }; said() }
}

/** La largeur utile d'une page, en points. */
internal val LocalPageWidth = androidx.compose.runtime.staticCompositionLocalOf { 360f }

/** La largeur de chaque choix sur une ligne, à la taille de texte de l'appareil. */
@Composable
private fun widths(c: Control.Choice, tight: Boolean = c.options.size > 4): List<Float> {
    val context = androidx.compose.ui.platform.LocalContext.current
    val d = androidx.compose.ui.platform.LocalDensity.current
    val names = c.options.map { it.name }
    // Au-delà de quatre, une rangée étirée serre ses lettres et ses marges.
    return remember(names, d, tight) { names.map { fr.leslignesclaires.kybernow.ui.cristal.textWidth(context, d, it, KnStyle(false, 550, if (tight) 86f else 100f, 14.5f, 1.45f)) + if (tight) 11 else 28 } }
}

@OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)
@Composable
private fun ControlView(x: Setting, c: Control, stretch: Boolean) {
    val p = LocalCristal.current
    when (c) {
        is Control.Choice -> if (c.list) Formats(x, c) else Column {
            // Trop de mots pour une ligne : plusieurs rangées plutôt que des mots coupés.
            val w = widths(c, stretch && c.options.size > 4)
            val room = LocalPageWidth.current - 6
            val rows = ArrayList<List<Int>>()
            if (w.sum() <= room) rows += w.indices.toList() else {
                var row = ArrayList<Int>(); var used = 0f
                for (i in w.indices) { val need = w[i] * 1.18f + 17; if (row.isNotEmpty() && (used + need > room || row.size == 4)) { rows += row; row = ArrayList(); used = 0f }; row += i; used += need }
                rows += row
            }
            rows.forEachIndexed { k, r -> ChoiceRow(x.label, r.map { it to c.options[it].name }, c.at, c.go, if (stretch) Modifier.fillMaxWidth().padding(top = if (k > 0) 6.dp else 0.dp) else Modifier, enabled = { x.enabled && c.options[it].off == null }, stretch = stretch) }
        }
        is Control.Switch -> {}
        is Control.Level -> LevelView(x, c)
        // Deux boutons trop longs pour une ligne (grands textes) : l'un sous l'autre.
        is Control.Button -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            if (c.state.isNotEmpty()) KText(c.state, KnStyle.body(15f, 500), Modifier.weight(1f, fill = false).padding(end = 2.dp), p.muted)
            KButton(c.title, c.go, kind = if (c.primary) Kind.Primary else Kind.Outline, scale = Scale.Small, enabled = x.enabled)
            c.more?.let { KButton(it.first, it.second, scale = Scale.Small, enabled = x.enabled) }
        }
        is Control.Fact -> KText(c.value, if (c.mono) KnStyle.mono(14f) else KnStyle.body(15.5f), Modifier.widthIn(max = 240.dp), p.textSecond, align = 1)
        is Control.Own -> c.view()
    }
}

/** Le format vidéo : une ligne par format, avec ce qu'il vaut ; impossible, il reste là, barré, et dit pourquoi. */
@Composable
private fun Formats(x: Setting, c: Control.Choice) {
    val p = LocalCristal.current
    Column(Modifier.semantics { contentDescription = x.label }) {
        c.options.forEachIndexed { i, o ->
            val on = i == c.at
            // Rien à en dire (une app) : le nom prend la ligne.
            val alone = o.off == null && o.help.isEmpty()
            Pressable({ c.go(i) }, Modifier.fillMaxWidth(), x.enabled && o.off == null, Role.RadioButton, focus = FocusLook(8.dp, (-2).dp), align = Alignment.CenterStart, selected = on) { press ->
                Row(Modifier.fillMaxWidth().ground(if (on) p.surface else press.wash(p), CutShape(8.dp), if (on) p.line else androidx.compose.ui.graphics.Color.Unspecified).heightIn(min = 54.dp).padding(horizontal = 10.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                    CheckMark(on, o.off != null, Modifier.size(16.dp))
                    KText(o.name, KnStyle.body(15.5f, if (o.off == null) 620 else 500), Modifier.padding(start = 12.dp).then(if (alone) Modifier.weight(1f) else Modifier.width(88.dp * LocalDensity.current.fontScale.coerceIn(1f, 1.5f))), if (o.off == null) p.text else p.muted, maxLines = if (alone) 2 else 1, fit = !alone)
                    if (!alone) KText(o.off ?: o.help, KnStyle.body(14.5f, leading = 1.32f), Modifier.weight(1f), if (on) p.textSecond else p.muted)
                }
            }
        }
    }
}

/** La case d'un choix : les deux moitiés quand il est pris, un trait oblique quand il n'est pas possible. */
@Composable
internal fun CheckMark(on: Boolean, off: Boolean, modifier: Modifier, lit: Boolean = false) {
    val p = LocalCristal.current
    val path = remember { Path() }
    Spacer(modifier.drawBehind {
        val s = size.width
        val r = CornerRadius(s * 0.25f)
        val w = s * 0.1f
        if (off && !on) return@drawBehind drawLine(p.faint, Offset(s * 0.12f, s * 0.88f), Offset(s * 0.88f, s * 0.12f), w, StrokeCap.Round)
        if (!on) return@drawBehind drawRoundRect(p.faint, Offset(w / 2, w / 2), Size(s - w, s - w), r, Stroke(w))
        drawRoundRect(p.accent, cornerRadius = r)
        path.reset(); path.moveTo(r.x, 0f); path.lineTo(s * 0.96f, 0f); path.lineTo(0f, s * 0.96f); path.lineTo(0f, r.x); path.quadraticTo(0f, 0f, r.x, 0f); path.close()
        // Sur une ligne claire (le focus d'une télé), la moitié de l'ordinateur devient sombre.
        drawPath(path, if (lit) androidx.compose.ui.graphics.Color(0xFF05070A) else p.plaster)
    })
}

/** Une valeur qui se glisse : en grand, d'où elle vient, puis la règle. Rien ne change tant que le doigt tient. */
@Composable
private fun LevelView(x: Setting, c: Control.Level) {
    val p = LocalCristal.current
    var draft by remember(c.value) { mutableFloatStateOf(c.value.toFloat()) }
    val done by rememberUpdatedState(c.go)
    fun place(v: Float) = (if (c.log) ln(v / c.from) / ln(c.to.toFloat() / c.from) else (v - c.from) / (c.to - c.from)).coerceIn(0f, 1f)
    fun value(q: Float): Float { val v = if (c.log) c.from * exp(q * ln(c.to.toFloat() / c.from)) else c.from + q * (c.to - c.from); return ((v / c.step).roundToInt() * c.step).toFloat().coerceIn(c.from.toFloat(), c.to.toFloat()) }
    val path = remember { Path() }
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            KText(c.say(draft.roundToInt()), KnStyle.mono(32f, leading = 1.2f), Modifier.alignByBaseline())
            KText(c.unit, KnStyle.mono(16f), Modifier.alignByBaseline().padding(start = 10.dp), p.textSecond)
            if (c.who.isNotEmpty()) KText(c.who, KnStyle.body(14.5f), Modifier.alignByBaseline().padding(start = 16.dp), p.muted)
        }
        fun step(d: Int) { val q = value((place(draft) + d * 0.025f).coerceIn(0f, 1f)); draft = if (q != draft) q else (draft + d * c.step).coerceIn(c.from.toFloat(), c.to.toFloat()); done(draft.roundToInt()) }
        val i = remember { MutableInteractionSource() }
        val focused by i.collectIsFocusedAsState()
        Box(
            Modifier.fillMaxWidth().height(48.dp)
                .focusRing(focused && LocalInputModeManager.current.inputMode == InputMode.Keyboard, p.accent, 8.dp, 2.dp)
                // Au clavier : les flèches règlent, Début et Fin vont au bout.
                .onKeyEvent { e ->
                    val d = when (e.key) { Key.DirectionLeft, Key.Minus -> -1; Key.DirectionRight, Key.Plus -> 1; Key.PageDown -> -4; Key.PageUp -> 4; Key.MoveHome -> Int.MIN_VALUE; Key.MoveEnd -> Int.MAX_VALUE; else -> return@onKeyEvent false }
                    if (e.type == KeyEventType.KeyDown) when (d) { Int.MIN_VALUE -> { draft = c.from.toFloat(); done(c.from) }; Int.MAX_VALUE -> { draft = c.to.toFloat(); done(c.to) }; else -> step(d) }
                    true
                }
                .focusable(x.enabled, i)
                .semantics { contentDescription = x.label; stateDescription = "${c.say(draft.roundToInt())} ${c.unit}".trim(); progressBarRangeInfo = ProgressBarRangeInfo(draft, c.from.toFloat()..c.to.toFloat()); setProgress { v -> draft = value(place(v)); done(draft.roundToInt()); true } }
                .pointerInput(c.from, c.to) {
                    awaitEachGesture {
                        val d = awaitFirstDown()
                        val w = 20.dp.toPx()
                        fun at(px: Float) { draft = value(((px - w / 2) / (size.width - w)).coerceIn(0f, 1f)) }
                        // Un doigt posé pour faire défiler la page ne règle rien : il faut glisser de côté, ou toucher sans bouger.
                        val slide = awaitHorizontalTouchSlopOrCancellation(d.id) { change, _ -> at(change.position.x); change.consume() }
                        if (slide != null) { horizontalDrag(slide.id) { at(it.position.x); it.consume() }; done(draft.roundToInt()) }
                        else currentEvent.changes.firstOrNull { it.id == d.id }?.let { if (it.changedToUp()) { at(it.position.x); it.consume(); done(draft.roundToInt()) } }
                    }
                }.drawBehind {
                    val h = 10.dp.toPx()
                    val w = 20.dp.toPx()
                    val y = (size.height - h) / 2
                    val q = place(draft) * (size.width - w) + w / 2
                    val r = CornerRadius(2.dp.toPx())
                    drawRoundRect(p.line, Offset(0f, y), Size(size.width, h), r)
                    drawRoundRect(p.accent, Offset(0f, y), Size(q, h), r)
                    // La poignée : les deux moitiés.
                    val k = Offset(q - w / 2, (size.height - 28.dp.toPx()) / 2)
                    val s = Size(w, 28.dp.toPx())
                    drawRoundRect(p.background, Offset(k.x - 3.dp.toPx(), k.y), Size(w + 6.dp.toPx(), s.height), CornerRadius(5.dp.toPx()))
                    drawRoundRect(p.accent, k, s, CornerRadius(4.dp.toPx()))
                    path.reset(); path.moveTo(k.x, k.y); path.lineTo(k.x + w, k.y); path.lineTo(k.x, k.y + s.height); path.close()
                    drawPath(path, p.plaster)
                },
        )
        if (c.log) {
            val marks = listOf(c.from, 20, 50, 100, 250, 500, 1000, 2500).filter { it <= c.to }.let { if (it.last() != c.to) it + c.to else it }
            androidx.compose.ui.layout.Layout({ marks.forEach { KText("$it", KnStyle.mono(12.5f, tracking = -0.04f), color = p.muted, spoken = "") } }, Modifier.fillMaxWidth()) { all, k ->
                val q = all.map { it.measure(k.copy(minWidth = 0)) }
                val w = 20.dp.toPx()
                layout(k.maxWidth, q[0].height) {
                    var end = -1
                    q.forEachIndexed { i, a -> val at = (place(marks[i].toFloat()) * (k.maxWidth - w) + w / 2 - a.width / 2f).roundToInt().coerceIn(0, k.maxWidth - a.width); if (at > end + 4) { a.place(at, 0); end = at + a.width } }
                }
            }
        }
        c.back?.let { (word, go) -> KButton(word, go, Modifier.padding(top = 6.dp), kind = Kind.Bare, scale = Scale.Small, ink = p.accent, padding = 0.dp) }
    }
}
