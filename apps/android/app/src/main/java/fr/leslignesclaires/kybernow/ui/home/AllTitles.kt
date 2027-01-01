package fr.leslignesclaires.kybernow.ui.home

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.withFrameNanos
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.*
import fr.leslignesclaires.kybernow.ui.cristal.LocalHold
import java.text.Normalizer

/** Ce que l'on cherche dans « Tout voir » : sans accents ni majuscules, dans l'ordre de l'accueil. */
data class TitleSearch(val words: String = "", val source: String = "") {
    fun found(list: List<Title>): List<Title> {
        val all = plain(words).split(' ').filter { it.isNotEmpty() }
        return list.filter { x -> (source.isEmpty() || x.source == source) && plain("${x.name} ${x.sourceName}").let { text -> all.all { it in text } } }
    }

    companion object {
        private val marks = Regex("\\p{Mn}+")
        fun plain(s: String): String = marks.replace(Normalizer.normalize(s, Normalizer.Form.NFKD), "").lowercase()
    }
}

/**
 * « Tout voir » : tous les titres d'un ordinateur, avec une recherche et un filtre par origine. Une feuille au téléphone, une
 * surface sur tout l'écran ailleurs. L'étoile (un appui long à la télé) met en favori ; un invité n'a ni l'une ni l'autre.
 */
@Composable
fun BoxScope.AllTitles(shown: Boolean, item: StageItem, a: ShelfActions, form: Form, onDismiss: () -> Unit, bars: Bars, start: TitleSearch = TitleSearch()) {
    val shelf = item.shelf as? Shelf.Titles
    val open = shown && shelf != null && !shelf.lent
    var search by remember(open) { mutableStateOf(start) }
    val t = texts()
    val name = t.link("titles.tout")
    val list = shelf?.list.orEmpty()
    val found = remember(list, search) { search.found(list) }
    val games = found.any { !it.app }
    val heading = t.link(if (list.isNotEmpty() && list.all { it.app }) "titles.apps" else "titles.mixte")
    val count = if (found.size == 1) t.link("titles.countOne") else t.link("titles.count", "x" to "%,d".format(found.size))
    val sources = remember(list) { listOf("steam", "epic", "gog", "ubisoft", "app").filter { s -> list.any { it.source == s } } }
    val choices = if (sources.size < 2) emptyList() else listOf("" to t.link("titles.sources.tout")) + sources.map { it to t.link("titles.sources.$it") }
    // Rien ne s'ouvre d'ici (liste partie, ordinateur prêté) : fermée pour de bon, elle ne revient pas toute seule.
    if (shown && (shelf == null || shelf.lent)) LaunchedEffect(Unit) { onDismiss() }
    SteadyShelf(open to found.map { it.id }, a) { a ->
        // Un titre choisi ferme la liste, puis s'ouvre ; un invité la garde.
        val hold by rememberUpdatedState(LocalHold.current)
        val go = { x: Title -> if (!hold() && shelf?.opens == true) { onDismiss(); a.open(x) } }
        val star: ((Title) -> Unit)? = a.favorite.takeIf { shelf?.opens == true && !item.friend }
        val note = shelf?.note.orEmpty().takeIf { search == TitleSearch() }.orEmpty()

        if (form == Form.Phone) return@SteadyShelf Sheet(open, name, onDismiss, Modifier.fillMaxHeight(), spacing = 0.dp, side = 20.dp, bottom = 0.dp, top = 64.dp, full = true) {
            val p = LocalCristal.current
            Row(Modifier.arrives().fillMaxWidth().padding(bottom = 14.dp), Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
                KText(heading, KnStyle.title(25f), Modifier.weight(1f), title = true, maxLines = 1)
                KText(count, KnStyle.body(16f), Modifier.semantics { liveRegion = LiveRegionMode.Polite }, p.muted, maxLines = 1)
            }
            KField(search.words, { search = search.copy(words = it) }, Modifier.arrives(), prompt = t.link("titles.chercher"), icon = Icons.loupe, height = 46.dp)
            if (choices.isNotEmpty()) Box(Modifier.arrives().padding(top = 12.dp).bleed(20.dp).horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp)) {
                ChoiceRow(t.link("titles.source"), choices, search.source, { search = search.copy(source = it) }, stretch = false)
            }
            Grid(found, 3, 14.dp, 18.dp, PaddingValues(20.dp, 4.dp, 20.dp, bars.bottom + 40.dp), Modifier.padding(top = 14.dp).bleed(20.dp).weight(1f), search, { search = TitleSearch() }, note) { x, _ -> Tile(x, 9.dp, x.app && games, shelf?.opens == true, go, star) }
        }

        Veil(open, onDismiss)
        BackHandler(open, onDismiss)
        val tv = form == Form.Tv
        Tinted(LocalCristal.current.solid) {
            val p = LocalCristal.current
            val shape = CutShape(if (tv) 28.dp else KnTokens.Radius.card)
            val edge = when (form) { Form.Tv -> PaddingValues(70.dp, 54.dp, 70.dp, 44.dp); Form.PhoneLand -> PaddingValues(24.dp, 12.dp, 24.dp, 12.dp); else -> PaddingValues(40.dp, bars.top + 34.dp, 40.dp, bars.bottom + 26.dp) }
            Window(open, Modifier.align(Alignment.Center).fillMaxSize()) { Surface45(open, Modifier.padding(edge).fillMaxSize(), shape = shape) {
                val side = if (tv) 56.dp else 28.dp
                Column(Modifier.semantics { paneTitle = name }.fillMaxSize().ground(p.surface, shape, p.line, if (tv) 2.dp else 1.dp).focusGroup().padding(top = if (tv) 44.dp else if (form == Form.PhoneLand) 14.dp else 24.dp)) {
                    Row(Modifier.arrives().fillMaxWidth().padding(horizontal = side), Arrangement.spacedBy(18.dp), Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            KText(heading, KnStyle.title(if (tv) 50f else if (form == Form.PhoneLand) 22f else 28f), title = true, maxLines = 1)
                            KText(item.name + " · " + count, KnStyle.body(if (tv) 28f else 16f), Modifier.padding(top = 3.dp).semantics { liveRegion = LiveRegionMode.Polite }, p.muted, maxLines = 1)
                        }
                        KField(
                            search.words, { search = search.copy(words = it) }, Modifier.width(if (tv) 520.dp else if (form == Form.PhoneLand) 260.dp else 330.dp), prompt = t.link("titles.chercher"), icon = Icons.loupe,
                            text = if (tv) 27f else 16f, height = if (tv) 76.dp else 46.dp,
                        )
                        if (!tv) IconButton(Icons.non, t.link("start.common.close"), onDismiss)
                    }
                    if (choices.isNotEmpty() && tv) Row(Modifier.arrives().padding(start = side, top = 22.dp).focusGroup(), Arrangement.spacedBy(6.dp)) {
                        for ((k, n) in choices) TvButton(n, { search = search.copy(source = k) }, look = TvLook.Choice, active = k == search.source)
                    } else if (choices.isNotEmpty()) Box(Modifier.arrives().padding(top = if (form == Form.PhoneLand) 10.dp else 18.dp).horizontalScroll(rememberScrollState()).padding(horizontal = side)) {
                        ChoiceRow(t.link("titles.source"), choices, search.source, { search = search.copy(source = it) }, stretch = false)
                    }
                    val columns = when (form) { Form.Tv, Form.PhoneLand -> 8; Form.TabletPortrait -> 5; else -> 8 }
                    // Le premier focus est à la grille entière, qui reste quand la liste change : ni la recherche, ni le filtre, ni une
                    // jaquette relue en remontant ne le reprennent.
                    Box((if (tv) firstFocus().focusGroup() else Modifier).weight(1f)) { Grid(
                        found, columns, if (tv) 28.dp else 18.dp, if (tv) 26.dp else 18.dp, if (tv) PaddingValues(56.dp, 24.dp, 56.dp, 24.dp) else PaddingValues(28.dp, 6.dp, 28.dp, 28.dp),
                        Modifier.padding(top = if (tv) 10.dp else 18.dp).fillMaxHeight(), search, { search = TitleSearch() }, note, tv,
                    ) { x, spot -> if (tv) TvTile(x, shelf?.opens == true, go, star, spot) else Tile(x, 9.dp, x.app && games, shelf?.opens == true, go, star) } }
                    if (tv) Box(Modifier.align(Alignment.End).padding(end = 56.dp, bottom = 26.dp, top = 10.dp)) { TvLegend(hold = if (star != null) t.link("titles.maintenir") else null) }
                }
            } }
        }
    }
}

/** Les jaquettes, ou la phrase qui dit qu'il n'y en a pas. */
@Composable
private fun Grid(
    found: List<Title>, columns: Int, across: Dp, down: Dp, inside: PaddingValues, modifier: Modifier, search: TitleSearch, clear: () -> Unit, note: String, tv: Boolean = false, tile: @Composable (Title, Modifier) -> Unit,
) {
    val t = texts()
    if (found.isEmpty()) return Column(modifier.fillMaxWidth().padding(vertical = if (tv) 120.dp else 70.dp), Arrangement.spacedBy(if (tv) 28.dp else 16.dp), Alignment.CenterHorizontally) {
        KText(t.link("titles.aucun", "q" to search.words.trim()), KnStyle.body(if (tv) 30f else 16f, 620), wrap = Wrap.Balance, align = 0)
        if (tv) TvButton(t.link("titles.effacer"), clear) else KButton(t.link("titles.effacer"), clear)
    }
    val grid = rememberLazyGridState()
    val steps = if (tv) rememberGridSteps(found, columns, grid) else null
    LazyVerticalGrid(GridCells.Fixed(columns), modifier.fillMaxWidth().then(steps?.keys ?: Modifier), grid, contentPadding = inside, horizontalArrangement = Arrangement.spacedBy(across), verticalArrangement = Arrangement.spacedBy(down)) {
        itemsIndexed(found, key = { _, x -> x.id }) { _, x -> Box(Modifier.animateItem(), Alignment.BottomStart) { tile(x, steps?.spot(x.id) ?: Modifier) } }
        if (note.isNotEmpty()) item(span = { GridItemSpan(maxLineSpan) }) { KText(note, KnStyle.body(if (tv) 26f else 15f), color = LocalCristal.current.muted) }
    }
}

/**
 * Haut et bas gardent la colonne. Laissé à lui-même, le focus tombe au début d'une rangée qui n'est pas encore à l'écran :
 * elle ne se compose qu'en y arrivant, un titre à la fois.
 */
private class GridSteps(private val scope: CoroutineScope, private val state: LazyGridState, private val columns: Int) {
    var ids: List<String> = emptyList()
    private val spots = mutableMapOf<String, FocusRequester>()
    private var at = ""
    private var want = -1
    private var move: Job? = null

    fun spot(id: String): Modifier = Modifier.focusRequester(spots.getOrPut(id) { FocusRequester() }).onFocusChanged { if (it.isFocused) at = id else if (at == id) at = "" }

    val keys = Modifier.onPreviewKeyEvent { e ->
        val down = e.key == Key.DirectionDown
        if (e.type != KeyEventType.KeyDown || !down && e.key != Key.DirectionUp) return@onPreviewKeyEvent false
        // Touche tenue : on part de là où l'on va, pas de là où l'on est encore.
        val i = if (move?.isActive == true) want else ids.indexOf(at)
        when {
            i < 0 || !down && i < columns -> false
            down && i / columns == (ids.size - 1) / columns -> true
            else -> { go(if (down) minOf(i + columns, ids.size - 1) else i - columns, down); true }
        }
    }

    private fun go(i: Int, down: Boolean) {
        want = i
        move?.cancel()
        move = scope.launch {
            val seen = state.layoutInfo.visibleItemsInfo
            if (seen.none { it.index == i }) {
                val rows = seen.map { it.offset.y }.distinct().sorted()
                val step = if (rows.size > 1) rows[1] - rows[0] else seen.firstOrNull()?.size?.height ?: 0
                state.animateScrollBy(if (down) step.toFloat() else -step.toFloat(), tween(160))
                if (state.layoutInfo.visibleItemsInfo.none { it.index == i }) state.scrollToItem(i)
            }
            repeat(10) {
                if (runCatching { spots[ids.getOrNull(i)]?.requestFocus() }.getOrNull() == true) return@launch
                withFrameNanos { }
            }
        }
    }
}

@Composable
private fun rememberGridSteps(found: List<Title>, columns: Int, state: LazyGridState): GridSteps {
    val scope = rememberCoroutineScope()
    return remember(state, columns) { GridSteps(scope, state, columns) }.also { it.ids = found.map { x -> x.id } }
}

@Composable
private fun Tile(x: Title, radius: Dp, low: Boolean, opens: Boolean, go: (Title) -> Unit, star: ((Title) -> Unit)?) {
    val t = texts()
    val p = LocalCristal.current
    Box {
        Seen(opens, x.name + ", " + x.sourceName, { go(x) }, star?.let { { it(x) } }, FocusLook(11.dp, 4.dp)) {
            Column {
                // Un carré d'app se pose au bas de sa ligne, à côté des jaquettes.
                if (low) Spacer(Modifier.fillMaxWidth().aspectRatio(2f))
                Cover(x, Modifier.fillMaxWidth(), radius)
                KText(x.name, KnStyle(false, 600, 100f, 14.5f, 1.2f), Modifier.padding(start = 2.dp, top = 9.dp), maxLines = 1, spoken = "")
                KText(x.sourceName, KnStyle.body(14f), Modifier.padding(start = 2.dp, top = 1.dp, end = 22.dp), p.muted, maxLines = 1, spoken = "")
            }
        }
        if (star != null) Box(Modifier.align(Alignment.BottomEnd).offset(14.dp, 13.dp)) {
            Pressable({ star(x) }, Modifier.size(44.dp), label = t.link(if (x.favorite) "titles.retirer" else "titles.mettre", "t" to x.name), focus = FocusLook(9.dp, (-8).dp)) {
                Box(contentAlignment = Alignment.Center) { Picto(Icons.etoile, sideFor(15f), color = if (x.favorite) p.accent else p.muted, filled = x.favorite) }
            }
        }
    }
}

@Composable
private fun TvTile(x: Title, opens: Boolean, go: (Title) -> Unit, star: ((Title) -> Unit)?, spot: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    TvPressable({ go(x) }, spot, 1.075f, x.name + if (x.favorite) ", " + t.link("titles.favori") else "", onLong = star?.let { { it(x) } }, inert = !opens) { f ->
        Column {
            Box(Modifier.fillMaxWidth().tvHalo(f, p.text, if (x.app) 42.dp else 14.dp)) {
                Cover(x, Modifier.fillMaxWidth(), 14.dp, shaded = !f)
                if (x.favorite) Box(Modifier.align(Alignment.TopEnd).padding(10.dp).size(38.dp).ground(Color(0xA805070A), CutShape(9.dp)), Alignment.Center) { Picto(Icons.etoile, 26.4.dp, color = Color.White, filled = true) }
            }
            KText(x.name, KnStyle.body(24f, 550), Modifier.padding(top = 16.dp), maxLines = 1, spoken = "")
        }
    }
}

/** Un titre : une commande, ou une image pour qui le voit sans pouvoir l'ouvrir. */
@Composable
internal fun Seen(opens: Boolean, label: String, go: () -> Unit, star: (() -> Unit)?, focus: FocusLook, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    if (opens) Pressable(go, modifier, label = label, onLongClick = star, focus = focus, align = Alignment.TopStart) { content() }
    else Box(modifier.semantics(mergeDescendants = true) { contentDescription = label }, propagateMinConstraints = true) { content() }
}

/** Déborde de sa colonne, de [side] de chaque côté : ce qui défile va jusqu'aux bords de la feuille. */
private fun Modifier.bleed(side: Dp) = layout { m, c ->
    val s = side.roundToPx()
    val p = m.measure(c.copy(minWidth = c.maxWidth + 2 * s, maxWidth = c.maxWidth + 2 * s))
    layout(p.width - 2 * s, p.height) { p.place(-s, 0) }
}
