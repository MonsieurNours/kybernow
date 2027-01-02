package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.HomeTitle
import fr.leslignesclaires.kybernow.core.TitlesSettings
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.IconButton
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts
import fr.leslignesclaires.kybernow.ui.home.Cover
import fr.leslignesclaires.kybernow.ui.home.title

/** Les magasins d'abord, dans l'ordre des maquettes ; les apps en dernier. */
private val ORDER = listOf("steam", "epic", "gog", "ubisoft")

/** Les origines des titres de cette liste, dans l'ordre de ses filtres. */
internal fun origins(list: List<HomeTitle>): List<HomeTitle> = list.distinctBy { it.source }.sortedBy { x -> ORDER.indexOf(x.source).let { if (it >= 0) it else if (x.source == "app") 99 else 50 } }

/** « Titres trouvés » : tous ceux de l'ordinateur, ses favoris, et ce que l'accueil montre (docs/titres.md). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun FoundTitles(found: TitlesSettings, able: Boolean, star: (String, Boolean) -> Unit, show: (String, Boolean) -> Unit) {
    val t = texts()
    val p = LocalCristal.current
    // Deux colonnes quand la page en a la place, textes agrandis compris.
    val wide = LocalTablet.current && LocalPageWidth.current / androidx.compose.ui.platform.LocalDensity.current.fontScale >= 640f
    val few = if (wide) 8 else 5
    var filter by rememberSaveable { mutableStateOf<String?>(null) }
    var all by rememberSaveable { mutableStateOf(false) }
    val list = found.titles.filter { filter == null || it.source == filter }
    Column(Modifier.fillMaxWidth().alpha(if (able) 1f else 0.5f)) {
        FlowRow(Modifier.padding(top = 4.dp, bottom = 8.dp).semantics { contentDescription = t.settings("titles.filtre") }, Arrangement.spacedBy(6.dp), Arrangement.spacedBy(6.dp)) {
            val pick = { key: String? -> filter = key; all = false }
            Chip(t.settings("titles.tous"), found.titles.size, filter == null) { pick(null) }
            origins(found.titles).forEach { o -> Chip(if (o.source == "app") t.settings("titles.apps") else o.sourceText, found.titles.count { it.source == o.source }, filter == o.source) { pick(o.source) } }
        }
        val rows = (if (all) list else list.take(few)).chunked(if (wide) 2 else 1)
        val line = @Composable { i: Int ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(32.dp)) {
                rows[i].forEach { x -> key(x.id) { Line(x, i == 0, able, star, show, Modifier.weight(1f)) } }
                if (wide && rows[i].size == 1) Spacer(Modifier.weight(1f))
            }
        }
        // Ouverte, elle peut en avoir des centaines : elle défile dans son cadre et ne compose que ce qui s'y voit.
        if (all) LazyColumn(Modifier.fillMaxWidth().heightIn(max = (LocalConfiguration.current.screenHeightDp * 0.7f).dp)) { items(rows.size, key = { rows[it].first().id }) { line(it) } }
        else rows.indices.forEach { line(it) }
        if (list.size > few) KButton(if (all) t.settings("titles.moins") else t.settings("titles.tout", "x" to "${list.size}"), { all = !all }, kind = Kind.Bare, scale = Scale.Small)
        KText(t.settings("titles.compte", "x" to "${found.titles.count { it.shown }}", "y" to "${found.titles.size}"), KnStyle.body(14.5f), Modifier.padding(top = 6.dp), p.muted)
        found.notes.filter { it.isNotBlank() }.forEach { KText(it, KnStyle.body(14.5f), Modifier.padding(top = 4.dp), p.muted) }
    }
}

@Composable
private fun Chip(name: String, n: Int, on: Boolean, pick: () -> Unit) {
    val p = LocalCristal.current
    Pressable(pick, role = Role.RadioButton, label = "$name, $n", selected = on) { s ->
        Row(
            Modifier.ground(if (on) p.accent.copy(alpha = 0.11f) else if (s.hover) p.surface else Color.Transparent, CutShape(8.dp), if (on) p.accent else p.line, if (on) 1.6.dp else 1.dp).heightIn(min = 44.dp).padding(horizontal = 14.dp),
            Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
        ) {
            KText(name, KnStyle.body(14.5f, 560), color = if (on) p.text else p.textSecond, maxLines = 1)
            KText("$n", KnStyle.mono(12.5f), color = p.muted, maxLines = 1)
        }
    }
}

@Composable
private fun Line(x: HomeTitle, first: Boolean, able: Boolean, star: (String, Boolean) -> Unit, show: (String, Boolean) -> Unit, modifier: Modifier) {
    val t = texts()
    val p = LocalCristal.current
    Row(
        modifier.drawBehind {
            val h = 1.dp.toPx()
            if (first) drawRect(p.line, size = Size(size.width, h))
            drawRect(p.line, Offset(0f, size.height - h), Size(size.width, h))
        }.heightIn(min = 62.dp).padding(vertical = 4.dp),
        Arrangement.spacedBy(2.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.width(34.dp).alpha(if (x.shown) 1f else 0.45f).clearAndSetSemantics {}) { Cover(title(x, true), radius = 5.dp, shaded = false) }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            KText(x.name, KnStyle.body(15.5f, if (x.shown) 620 else 500, 1.25f), color = if (x.shown) p.text else p.muted, maxLines = 2)
            KText((if (x.source == "app") t.settings("titles.app") else x.sourceText) + if (x.shown) "" else " · " + t.settings("titles.cache"), KnStyle.body(14f), color = p.muted, maxLines = 2)
        }
        IconButton(Icons.etoile, t.settings("titles.fav", "a" to x.name), { star(x.id, !x.favourite) }, Modifier.semantics { selected = x.favourite }, color = if (x.favourite) p.accent else Color.Unspecified, enabled = able, filled = x.favourite)
        IconButton(if (x.shown) Icons.oeil else Icons.oeilnon, t.settings("titles.montre", "a" to x.name), { show(x.id, !x.shown) }, Modifier.semantics { selected = x.shown }, enabled = able)
    }
}
