package fr.leslignesclaires.kybernow.session

import fr.leslignesclaires.kybernow.ui.cristal.take
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.core.ShortcutReminder
import fr.leslignesclaires.kybernow.core.ShortcutRow
import fr.leslignesclaires.kybernow.core.ShortcutSection
import fr.leslignesclaires.kybernow.core.ShortcutSheet
import fr.leslignesclaires.kybernow.session.bar.Command
import fr.leslignesclaires.kybernow.session.bar.Glass
import fr.leslignesclaires.kybernow.session.bar.Heading
import fr.leslignesclaires.kybernow.session.bar.LocalEm
import fr.leslignesclaires.kybernow.session.bar.Note
import fr.leslignesclaires.kybernow.session.bar.NoticeCard
import fr.leslignesclaires.kybernow.session.bar.Sign
import fr.leslignesclaires.kybernow.session.bar.Signs
import fr.leslignesclaires.kybernow.session.bar.em
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.ground

/**
 * « Raccourcis » (docs/link-ui.md, section « Raccourcis ») : la liste, telle que le cœur la donne, en deux colonnes quand
 * la place le permet. Chaque ligne prend le focus (télécommande, manette, flèches du clavier) : la liste suit. Le focus
 * reste dans la liste, et un toucher à côté la ferme (la même touche, Échap, B et Retour aussi : l'activité).
 */
@Composable
internal fun ShortcutsSheet(sheet: ShortcutSheet, onClose: () -> Unit, modifier: Modifier = Modifier) = CompositionLocalProvider(LocalEm provides if (LocalTv.current) 26f else 16f) {
    val tv = LocalTv.current
    val first = remember { FocusRequester() }
    // Une image d'attente : la vue d'interface peut venir de passer de GONE à visible.
    LaunchedEffect(sheet) { withFrameNanos { }; take(first) { false } }
    BoxWithConstraints(modifier.fillMaxSize().drawBehind { drawRect(Color(0x66050709)) }.pointerInput(onClose) { detectTapGestures { onClose() } }.testTag("raccourcis"), Alignment.Center) {
        val two = maxWidth > 900.dp && sheet.sections.size > 1
        val high = maxHeight
        Column(
            Modifier.navigationBarsPadding().padding(14.dp).widthIn(max = 57f.em).heightIn(max = high).ground(Color(0xF2090D12), CutShape(if (tv) 14.dp else 10.dp, if (tv) 40.dp else 22.dp), Glass.line)
                .pointerInput(Unit) { detectTapGestures { } }.focusProperties { onExit = { cancelFocusChange() } }.focusGroup().semantics { paneTitle = sheet.title },
        ) {
            Row(Modifier.fillMaxWidth().heightIn(min = if (tv) 84.dp else 56.dp).padding(start = 1.35f.em, end = 0.4f.em), verticalAlignment = Alignment.CenterVertically) {
                KText(sheet.title, KnStyle(false, 640, 112f, LocalEm.current * 1.2f, 1.06f), Modifier.weight(1f), Glass.text, title = true, shaded = false)
                Command(onClose, Modifier.size(if (tv) 62.dp else 44.dp), 8.dp, label = sheet.close) { Box(contentAlignment = Alignment.Center) { Sign(Icons.non, 1.34f, Glass.second) } }
            }
            // Deux colonnes de longueurs voisines, les rubriques dans l'ordre.
            val half = sheet.sections.sumOf { it.rows.size + 2 } / 2
            var sum = 0
            val cut = if (two) sheet.sections.indexOfFirst { s -> sum += s.rows.size + 2; sum >= half } + 1 else sheet.sections.size
            Row(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(1.35f.em, 0.2f.em, 1.35f.em, 1.35f.em), Arrangement.spacedBy(2.4f.em)) {
                for (part in listOf(sheet.sections.take(cut), sheet.sections.drop(cut)).filter { it.isNotEmpty() }) Column(Modifier.weight(1f), Arrangement.spacedBy(1.3f.em)) { part.forEach { Section(it, if (it === sheet.sections.first()) first else null) } }
            }
        }
    }
}

@Composable
private fun Section(s: ShortcutSection, first: FocusRequester?) = Column {
    Heading(s.title)
    s.note?.let { Note(it, Modifier.padding(top = 0.1f.em, bottom = 0.4f.em)) }
    s.rows.forEachIndexed { i, r -> Row_(r, i > 0, if (i == 0 && first != null) Modifier.focusRequester(first) else Modifier) }
}

/** Les touches à gauche, ce qu'elles font à droite ; à l'étroit, l'action passe dessous : rien n'est rogné. */
@Composable
private fun Row_(row: ShortcutRow, rule: Boolean, modifier: Modifier) {
    val e = LocalEm.current
    val source = remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    BoxWithConstraints(modifier.fillMaxWidth().focusable(interactionSource = source).drawBehind {
        if (rule) drawRect(Glass.thin, size = Size(size.width, 1.dp.toPx()))
        if (focused) drawRect(Glass.light, Offset(-6.dp.toPx(), 0f), Size(size.width + 12.dp.toPx(), size.height))
    }.heightIn(min = if (LocalTv.current) 62.dp else 38.dp).padding(vertical = 3.dp), Alignment.CenterStart) {
        val keys = @Composable { Box(Modifier.ground(Color.Transparent, CutShape(5.dp), Color(0x4DE3EDF0)).padding(horizontal = 0.55f.em, vertical = 0.42f.em)) { KText(row.keys, KnStyle.body(e * 0.84f, 500, 1f), color = Glass.text, shaded = false) } }
        val action = @Composable { Column { KText(row.action, KnStyle.body(e, leading = 1.25f), color = Glass.second, shaded = false); row.whenText?.let { Note(it, size = 0.84f) } } }
        if (maxWidth < 21f.em && row.keys.length > 16) Column(verticalArrangement = Arrangement.spacedBy(3.dp)) { keys(); action() }
        else Row(horizontalArrangement = Arrangement.spacedBy(0.9f.em), verticalAlignment = Alignment.CenterVertically) { Box(Modifier.weight(1f, fill = false)) { keys() }; Box(Modifier.weight(1.4f, fill = false)) { action() } }
    }
}

/** L'avis du début de session, en bas de l'image : il ne prend ni le clavier ni le focus. */
@Composable
internal fun ShortcutsReminderCapsule(reminder: ShortcutReminder, modifier: Modifier = Modifier) = CompositionLocalProvider(LocalEm provides if (LocalTv.current) 26f else 16f) {
    NoticeCard(
        reminder.text, modifier.navigationBarsPadding().padding(horizontal = 14.dp, vertical = 18.dp).testTag("rappel-raccourcis"),
        when (reminder.icon) { ShortcutReminder.Icon.KEYBOARD -> Signs.keyboard; ShortcutReminder.Icon.GAMEPAD -> Icons.pad; ShortcutReminder.Icon.REMOTE -> Icons.tv },
    )
}
