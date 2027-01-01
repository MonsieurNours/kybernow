package fr.leslignesclaires.kybernow.ui.settings

import fr.leslignesclaires.kybernow.ui.cristal.ArrivalFocus
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvKey
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.TvPressable
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.model.AutoStep
import fr.leslignesclaires.kybernow.ui.AutoTestState
import kotlinx.coroutines.delay
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt

/**
 * Les réglages d'une télé, à la télécommande (docs/refonte-0.90/REGLAGES.md, « À la télé ») : la rubrique, le réglage, la
 * décision. L'aperçu garde sa place à droite et dit ce que la ligne visée changerait, avant de valider. Un interrupteur
 * bascule tout de suite ; un débit se règle à gauche et à droite. [picture] : la vitre d'« Image ». [start] : où
 * l'on arrive ; [list] : seulement visée dans la liste des rubriques.
 */
@Composable
fun TvSettings(subject: Subject, sections: List<Section>, onBack: () -> Unit, picture: ImageBitmap? = null, effects: Effects? = null, rate: Int = 0, start: Pair<String, String>? = null, choosing: Boolean = false, list: Boolean = false, test: AutoTestState? = null, onTested: () -> Unit = {}, onStopTest: () -> Unit = {}, facts: SchemeFacts = SchemeFacts()) {
    val t = texts()
    val p = LocalCristal.current
    var section by rememberSaveable { mutableStateOf(if (list) null else start?.first) }
    var setting by rememberSaveable { mutableStateOf(if (choosing) start?.second else null) }
    val memory = remember { mutableStateMapOf<String, String>().apply { start?.let { put("", it.first); if (it.second.isNotEmpty()) put(it.first, it.second) } } }
    val all = sections + listOfNotNull(subject.card)
    val s = all.firstOrNull { it.id == section }
    val x = s?.settings?.firstOrNull { it.id == setting }
    val inside = remember { FocusRequester() }
    // Le test du profil Auto se suit ici, sur « Profil » ; fini, ses réglages sont pris et la ligne le montre.
    var said by remember { mutableStateOf(false) }
    val tested by rememberUpdatedState(onTested)
    LaunchedEffect(test != null) { if (test != null) { said = false; section = "image"; setting = "profil"; memory["image"] = "profil" } }
    LaunchedEffect(test?.result != null) { if (test?.result != null) { tested(); setting = null; said = true } }
    LaunchedEffect(said) { if (said) { delay(3600); said = false } }
    fun up() { if (test != null) onStopTest() else if (setting != null) setting = null else if (section != null) section = null else onBack() }
    BackHandler { up() }
    // Ce que la ligne visée montre à droite.
    var seen by remember(section, setting) { mutableIntStateOf(-1) }
    val c = x?.control
    // Le réglage ouvert n'existe plus (la dernière vidéo supprimée) : la liste revient, et le focus avec elle.
    var held by remember(section, setting) { mutableStateOf(false) }
    if (x != null) held = true else if (held) LaunchedEffect(setting) { setting = null }

    Box(Modifier.fillMaxSize().drawBehind { drawRect(p.background) }.semantics { paneTitle = x?.label ?: s?.title ?: subject.name }) {
        TvHead(
            if (x != null) s.title else if (s != null) (if (subject.app) t.settings("tv.appSettings") else subject.name) else if (subject.app) "KyberNow Link" else subject.name,
            x?.label ?: s?.title ?: subject.what ?: t.settings(if (subject.app) "tv.appSettings" else "tv.yourComputer"), if (subject.app) 78 else 104,
        ) { if (subject.app) Mark(76.dp) else MiniBlock(104.dp, tint = subject.tint, alive = subject.alive) }
        // La liste de gauche
        // Une rubrique qui se déverrouille pendant qu'on la lit remplace « Retour » par sa liste : le focus y arrive de même.
        key(section, setting, s?.lock != null) {
            val first = remember { FocusRequester() }
            ArrivalFocus(first)
            Faded(Modifier.offset(82.dp, 216.dp).width(648.dp).height(864.dp).focusGroup()) {
                when {
                    s == null -> {
                        val at = memory[""]?.takeIf { m -> all.any { it.id == m } } ?: all.first().id
                        var n = 0
                        all.groupBy { if (it.side == Side.CARD) Side.COMPUTER else it.side }.forEach { (side, list) ->
                            if (side != Side.APP) Row(Modifier.padding(top = if (n > 0) 18.dp else 0.dp).height(58.dp).padding(horizontal = 24.dp).padding(bottom = 0.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) { HalfMark(side, Modifier.size(26.dp)); KText(if (side == Side.COMPUTER) subject.name else t.settings("tv.thisTv"), KnStyle(false, 600, 104f, 26f, 1.06f), color = p.muted, title = true, maxLines = 1) }
                            list.forEach { r ->
                                val i = n++
                                TvRow(r.title, "", r.icon, if (r.lock != null) Icons.cadenas else Icons.suite, Modifier.then(if (r.id == at) Modifier.focusRequester(first) else Modifier), onFocus = { seen = i }) { memory[""] = r.id; section = r.id }
                            }
                        }
                    }
                    s.lock != null -> Column(Modifier.padding(start = 24.dp, top = 20.dp), Arrangement.spacedBy(14.dp)) {
                        Picto(Icons.cadenas, 44.dp, color = p.accent)
                        KText(s.lock.title, KnStyle(false, 640, 112f, 36f, 1.15f), title = true)
                        KText(s.lock.text, KnStyle.body(26f), Modifier.padding(bottom = 16.dp), p.muted)
                        s.lock.act?.let { TvButton(it.first, it.second, Modifier.focusRequester(first).fillMaxWidth(), TvLook.Primary, height = 72.dp) }
                        TvButton(t.settings("tv.back"), { up() }, (if (s.lock.act == null) Modifier.focusRequester(first) else Modifier), TvLook.Action)
                    }
                    x == null -> {
                        val at = memory[s.id]?.takeIf { m -> s.settings.any { it.id == m } } ?: s.settings.firstOrNull()?.id
                        s.settings.forEachIndexed { i, y ->
                            TvRow(y.label, y.value(t), modifier = if (y.id == at) Modifier.focusRequester(first) else Modifier, strong = (y.control as? Control.Switch)?.on == true, enabled = y.enabled, onFocus = { seen = i; memory[s.id] = y.id }) {
                                when (val k = y.control) {
                                    is Control.Switch -> k.go(!k.on)
                                    is Control.Button -> k.go()
                                    is Control.Fact -> {}
                                    is Control.Choice, is Control.Level, is Control.Own -> { memory[s.id] = y.id; setting = y.id }
                                }
                            }
                        }
                        if (s.settings.isEmpty()) KText(t.settings("tv.setting.vide.label"), KnStyle.body(26f), Modifier.padding(24.dp), p.muted)
                    }
                    c is Control.Choice -> c.options.forEachIndexed { i, o ->
                        TvRow(o.name, "", mark = if (c.at < 0) null else i == c.at, off = o.off != null, modifier = if (i == c.at.coerceAtLeast(0)) Modifier.focusRequester(first) else Modifier, onFocus = { if (test?.error != null && seen >= 0 && seen != i) onStopTest(); seen = i }) { if (o.off == null) { c.go(i); setting = null } }
                    }
                    c is Control.Level -> TvLevel(c, Modifier.focusRequester(first)) { setting = null }
                    else -> { ArrivalFocus(inside); TvRow(t.settings("tv.back"), "", Icons.retour, modifier = Modifier.focusRequester(first), onFocus = {}) { setting = null } }
                }
            }
        }
        // L'aperçu, à droite
        val aimed = if (s != null && x == null) s.settings.getOrNull(seen) else null
        val room = if (s == null) all.getOrNull(seen) else s
        Box(Modifier.offset(800.dp, 72.dp).size(1010.dp, 568.dp).clip(CutShape(24.dp))) {
            val own = (x ?: aimed)?.control as? Control.Own
            when {
                own != null -> Box(Modifier.fillMaxSize().ground(p.surface, CutShape(24.dp), p.line).padding(44.dp).focusRequester(inside).focusGroup(), Alignment.CenterStart) { Larger { own.view() } }
                room?.id == "image" -> Glazing(picture, subject.name, Modifier.fillMaxSize(), 26f, 24.dp)
                (x ?: aimed)?.card != null -> (x ?: aimed)?.card?.invoke()
                room?.card != null -> room.card.invoke()
                room != null -> TvScheme(room, sections, subject.name, facts, x ?: aimed, if (x != null) seen else -1)
            }
        }
        Column(Modifier.offset(800.dp, 668.dp).width(1010.dp)) {
            val option = (c as? Control.Choice)?.options?.getOrNull(seen).takeIf { test == null }
            val step = test?.steps?.indexOfLast { it.state != AutoStep.State.WAITING }?.coerceAtLeast(0) ?: 0
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(24.dp), Alignment.CenterVertically) {
                KText(if (test != null) t.settings(if (test.error != null) "test.titre" else "tv.testRunning") else option?.name ?: x?.label ?: aimed?.label ?: room?.title ?: "", KnStyle(false, 640, 125f, 36f, 1.06f), Modifier.weight(1f), maxLines = 1, title = true, fit = true)
                val side = when {
                    test != null -> if (test.error == null && test.steps.isNotEmpty()) "${step + 1} / ${test.steps.size}" else ""
                    option?.off != null -> t.settings("tv.notPossibleHere")
                    option != null -> if ((c as Control.Choice).at == seen) t.settings("tv.rightNow") else ""
                    x == null && aimed == null && room != null -> t.settings(when (room.side) { Side.DEVICE -> "tv.forThisTvOnly"; Side.APP -> "tv.forAllYourComputersOn"; else -> "tv.forAllYourDevices" })
                    (x ?: aimed)?.later == true -> t.settings("prochaine")
                    else -> ""
                }
                if (side.isNotEmpty()) KText(side, KnStyle.body(26f, leading = 1.35f), color = p.muted)
            }
            val words = if (test != null) test.error ?: test.steps.getOrNull(step)?.title.orEmpty() else if (option != null) option.off ?: option.help.ifEmpty { x?.help.orEmpty() } else (x ?: aimed)?.let { y -> listOf(if (!y.enabled && s?.frozen.orEmpty().isNotEmpty()) s!!.frozen else y.help, y.said).filter { it.isNotEmpty() }.joinToString(" ") } ?: room?.help.orEmpty()
            KText(words, KnStyle.body(28f, leading = 1.38f), Modifier.padding(top = 8.dp).semantics { if (test != null) liveRegion = LiveRegionMode.Polite }, if (test?.error != null || test == null && option == null && (x ?: aimed)?.let { it.warn && it.said.isNotEmpty() } == true) p.warn else p.textSecond, maxLines = 4)
        }
        if (room?.id == "image" && effects != null && test == null) TvEffects(effects, rate, Modifier.offset(800.dp, 822.dp).width(1010.dp))
        TvKeys(Modifier.offset(800.dp, 1002.dp), adjusts = c is Control.Level)
        if (said) Row(
            Modifier.offset(96.dp, 968.dp).ground(p.text, CutShape(14.dp)).heightIn(min = 76.dp).padding(horizontal = 30.dp).semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            Arrangement.spacedBy(22.dp), Alignment.CenterVertically,
        ) { Picto(Icons.ok, 34.dp, color = DARK); KText(t.settings("tv.chosenByTheTestJust"), KnStyle.body(28f, 560), color = DARK) }
    }
}

/** Le haut d'une page de la télé : où l'on est, et ce qui est ouvert. [side] : la place du signe. */
@Composable
internal fun TvHead(over: String, title: String, side: Int = 78, sign: @Composable () -> Unit) {
    Row(Modifier.offset(96.dp, if (side > 78) 56.dp else 48.dp).height(104.dp), Arrangement.spacedBy(26.dp), Alignment.CenterVertically) {
        Box(Modifier.size(side.dp), Alignment.Center) { sign() }
        Column {
            KText(over, KnStyle.body(26f, leading = 1.35f), color = LocalCristal.current.muted, maxLines = 1)
            KText(title, KnStyle(false, 640, 125f, 46f, 1.08f), Modifier.width(560.dp), title = true, maxLines = 1, fit = true)
        }
    }
}

/** Les touches de la télécommande, en bas à droite. [adjusts] : une valeur se règle. */
@Composable
internal fun TvKeys(modifier: Modifier = Modifier, adjusts: Boolean = false) {
    val t = texts()
    val p = LocalCristal.current
    Row(modifier, Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
        val say = @Composable { icon: String?, word: String -> TvKey(icon); KText(word, KnStyle.body(24f), Modifier.padding(end = 20.dp), p.muted, spoken = "") }
        say(Icons.retour, t.settings("tv.back"))
        if (adjusts) say(null, t.settings("tv.confirm")) else { say(UPDOWN, t.settings("tv.move")); say(null, t.settings("tv.choose")) }
    }
}

/** Une action seule, à l'allure d'une ligne de la liste. */
@Composable
internal fun TvLine(name: String, modifier: Modifier = Modifier, go: () -> Unit) = TvRow(name, "", modifier = modifier, onFocus = {}, go = go)

/** L'encre d'une ligne claire : le focus, un mot bref. */
private val DARK = Color(0xFF05070A)

private const val UPDOWN = "M8.5 9.5L12 6L15.5 9.5M8.5 14.5L12 18L15.5 14.5"

/** Ce que la ligne écrit à droite. */
private fun Setting.value(t: fr.leslignesclaires.kybernow.ui.cristal.Texts) = when (val c = control) {
    is Control.Choice -> c.options.getOrNull(c.at)?.name.orEmpty()
    is Control.Switch -> t.settings(if (c.on) "yes" else "no")
    is Control.Level -> "${c.say(c.value)} ${c.unit}".trim()
    is Control.Button -> c.title
    is Control.Fact -> c.value
    is Control.Own -> c.value
}

/** Une ligne. [mark] : la case d'un choix ; nul : pas de case. */
@Composable
private fun TvRow(name: String, value: String, icon: String? = null, end: String? = null, modifier: Modifier = Modifier, mark: Boolean? = null, off: Boolean = false, strong: Boolean = false, enabled: Boolean = true, onFocus: () -> Unit, go: () -> Unit) {
    val p = LocalCristal.current
    // Inactive, une ligne se vise encore (l'aperçu dit pourquoi), mais OK n'y fait rien.
    val able = enabled && !off
    TvPressable({ if (able) go() }, modifier.fillMaxWidth(), selected = mark, label = if (value.isEmpty()) name else "$name, $value", inert = !able, onFocus = { if (it) onFocus() }) { f ->
        val dark = DARK
        Row(Modifier.fillMaxWidth().ground(if (f) p.text else Color.Transparent, CutShape(14.dp)).heightIn(min = 72.dp).padding(horizontal = 24.dp), Arrangement.spacedBy(20.dp), Alignment.CenterVertically) {
            if (mark != null) CheckMark(mark, false, Modifier.size(28.dp), f)
            if (icon != null) Picto(icon, 37.dp, color = if (f) dark else p.muted)
            KText(name, KnStyle.body(29f, 560, 1.18f), Modifier.weight(1f).drawWithContent { drawContent(); if (off) drawRect(p.faint, Offset(0f, size.height / 2), Size(size.width.coerceAtMost(name.length * 17f), 2.dp.toPx())) }, if (f) dark.copy(alpha = if (able) 1f else 0.55f) else if (!able) p.faint else p.textSecond, spoken = "")
            if (value.isNotEmpty()) KText(value, KnStyle.body(26f, 450, 1.18f), color = if (f) Color(0xFF2F3B45) else if (strong) p.text else p.muted, maxLines = 1, spoken = "", fit = true)
            if (end != null) Picto(end, 29.dp, color = if (f) dark else p.faint)
        }
    }
}

/** Un débit, un rang : gauche et droite, OK pour garder. */
@Composable
private fun TvLevel(c: Control.Level, modifier: Modifier, done: () -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    var v by remember { mutableIntStateOf(c.value) }
    fun place(q: Int) = (if (c.log) ln(q / c.from.toFloat()) / ln(c.to.toFloat() / c.from) else (q - c.from) / (c.to - c.from).toFloat()).coerceIn(0f, 1f)
    fun move(d: Int) {
        val q = place(v) + d * 0.025f
        val n = (((if (c.log) c.from * exp(q * ln(c.to.toFloat() / c.from)) else c.from + q * (c.to - c.from)) / c.step).roundToInt() * c.step).coerceIn(c.from, c.to)
        v = if (n != v) n else (v + d * c.step).coerceIn(c.from, c.to)
    }
    TvPressable({ if (v != c.value) c.go(v); done() }, modifier.fillMaxWidth().onPreviewKeyEvent { e ->
        if (e.key != Key.DirectionLeft && e.key != Key.DirectionRight) return@onPreviewKeyEvent false
        if (e.type == KeyEventType.KeyDown) move(if (e.key == Key.DirectionRight) 1 else -1)
        true
    }, label = "${c.say(v)} ${c.unit}".trim()) { f ->
        Column(Modifier.fillMaxWidth().ground(p.surface, CutShape(18.dp), if (f) p.text else p.lineStrong, if (f) 4.dp else 2.dp).padding(horizontal = 34.dp, vertical = 30.dp)) {
            Row { KText(c.say(v), KnStyle.mono(104f, leading = 1.1f, tracking = -0.06f), Modifier.alignByBaseline(), spoken = ""); KText(c.unit, KnStyle.mono(30f), Modifier.alignByBaseline().padding(start = 14.dp), p.muted, spoken = "") }
            Spacer(Modifier.padding(top = 18.dp).fillMaxWidth().height(18.dp).drawBehind {
                val r = CornerRadius(4.dp.toPx())
                drawRoundRect(p.line, cornerRadius = r)
                drawRoundRect(p.accent, size = Size(size.width * place(v), size.height), cornerRadius = r)
            })
            Row(Modifier.padding(top = 26.dp), Arrangement.spacedBy(10.dp), Alignment.CenterVertically) { TvKey(Icons.retour); TvKey(Icons.suite); KText(t.settings("tv.adjust"), KnStyle.body(24f), Modifier.padding(start = 6.dp), p.muted, spoken = "") }
        }
    }
    c.back?.let { (word, go) -> TvButton(word, { go(); done() }, Modifier.padding(top = 16.dp), TvLook.Action) }
}

@Composable
private fun TvEffects(e: Effects, rate: Int, modifier: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    Row(modifier.drawBehind { drawRect(p.line, Offset(0f, -19.dp.toPx()), Size(size.width, 2.dp.toPx())) }, Arrangement.spacedBy(24.dp)) {
        val cell = @Composable { name: String, words: String, mark: @Composable () -> Unit ->
            Column(Modifier.weight(1f)) { KText(name, KnStyle.body(26f, 620, 1.2f)); Box(Modifier.heightIn(min = 40.dp), Alignment.CenterStart) { mark() }; KText(words, KnStyle.body(24f, leading = 1.3f), color = p.muted, maxLines = 2) }
        }
        cell(t.settings("effets.net"), t.settings("effets.netT.${e.sharp - 1}")) { Facets(e.sharp, height = 21.dp) }
        cell(t.settings("effets.delai"), t.settings("effets.delaiT.${e.delayText}")) { Facets(e.delay, e.tooMuch, 21.dp) }
        cell(t.settings("effets.debit"), t.settings("effets.debitT.${e.rateText}")) { KText("$rate Mbit/s", KnStyle.mono(28f, tracking = -0.04f)) }
    }
}

/** La liste défile et s'estompe en bas tant qu'il reste à voir. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun Faded(modifier: Modifier, content: @Composable () -> Unit) {
    val s = rememberScrollState()
    // La liste ne bouge que si la ligne visée sort de l'écran, bas estompé compris ; Android TV la recentrerait à chaque pas.
    val edge = with(LocalDensity.current) { 120.dp.toPx() }
    val least = remember(edge) {
        object : BringIntoViewSpec {
            override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float) = if (offset < 0) offset else (offset + size - (containerSize - edge)).coerceAtLeast(0f)
        }
    }
    CompositionLocalProvider(LocalBringIntoViewSpec provides least) { Column(modifier.graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
        drawContent()
        if (s.maxValue in 1 until Int.MAX_VALUE && s.value < s.maxValue) { val h = 120.dp.toPx(); drawRect(Brush.verticalGradient(listOf(Color.Black, Color.Transparent), size.height - h, size.height), Offset(0f, size.height - h), Size(size.width, h), blendMode = BlendMode.DstIn) }
    }.verticalScroll(s).padding(bottom = 40.dp)) { content() } }
}

/** Une vue faite pour un écran qu'on tient, lisible à trois mètres. */
@Composable
internal fun Larger(content: @Composable () -> Unit) {
    val d = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(d.density * 1.75f, d.fontScale), LocalTv provides true, content = content)
}
