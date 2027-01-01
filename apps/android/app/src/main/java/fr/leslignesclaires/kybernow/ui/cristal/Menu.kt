package fr.leslignesclaires.kybernow.ui.cristal

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import kotlin.math.roundToInt

/** Une ligne d'un menu. */
@Immutable data class MenuEntry(val title: String, val icon: String?, val detail: String = "", val go: () -> Unit)

/**
 * Un menu né de sa commande [command] : une feuille au bas d'un téléphone, une dalle sous le bouton ailleurs, un dialogue
 * à la télé. [who] : de qui il parle (le compte).
 */
@Composable
fun BoxScope.ActionMenu(shown: Boolean, name: String, command: String, entries: List<MenuEntry>, form: Form, onDismiss: () -> Unit, who: Pair<String, String>? = null, width: Dp = 270.dp, bottom: Dp = 0.dp) {
    val commands = LocalCommands.current
    val go = { e: MenuEntry -> onDismiss(); e.go() }
    if (form == Form.Phone) return Sheet(shown, name, onDismiss, from = { commands[command] }, spacing = 2.dp, side = 14.dp, bottom = bottom) {
        if (who != null) WhoLine(who)
        entries.forEachIndexed { i, e -> MenuRow(e.title, e.icon, { go(e) }, Modifier.arrives().then(if (i == 0) firstFocus() else Modifier), e.detail.ifEmpty { null }, height = 52.dp) }
    }
    if (form == Form.Tv) return Dialog(shown, name, onDismiss, form, from = { commands[command] }) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp)) { entries.forEachIndexed { i, e -> TvButton(e.title, { go(e) }, Modifier.arrives().then(if (i == 0) firstFocus() else Modifier), icon = e.icon, look = TvLook.Outline) } }
    }
    Veil(shown, onDismiss, clear = true)
    BackHandler(shown, onDismiss)
    Tinted(LocalCristal.current.solid) {
        val p = LocalCristal.current
        // Contre sa commande : sous elle, ou au-dessus si elle est en bas ; jamais hors de l'écran.
        Layout({
            Window(shown) { Surface45(shown, from = { commands[command] }, shape = CutShape(KnTokens.Radius.card)) {
                Column(
                    Modifier.semantics { paneTitle = name }.width(width).shade(Color(0x4D05070A), 52.dp, 14.dp, shape = CutShape(KnTokens.Radius.card)).slab()
                        .verticalScroll(rememberScrollState()).focusGroup().padding(6.dp),
                ) {
                    if (who != null) WhoLine(who)
                    entries.forEachIndexed { i, e -> MenuRow(e.title, e.icon, { go(e) }, Modifier.arrives().then(if (i == 0) firstFocus() else Modifier), e.detail.ifEmpty { null }) }
                }
            } }
        }, Modifier.fillMaxSize()) { m, c ->
            val q = m.firstOrNull()?.measure(c.copy(minWidth = 0, minHeight = 0)) ?: return@Layout layout(c.maxWidth, c.maxHeight) {}
            val r = commands[command] ?: Rect(c.maxWidth.toFloat(), 0f, c.maxWidth.toFloat(), 0f)
            val gap = 6.dp.roundToPx()
            val edge = 12.dp.roundToPx()
            val x = (r.right.roundToInt() - q.width).coerceIn(edge, maxOf(edge, c.maxWidth - q.width - edge))
            val below = r.bottom.roundToInt() + gap
            val y = if (below + q.height <= c.maxHeight - edge) below else (r.top.roundToInt() - gap - q.height).coerceAtLeast(edge)
            layout(c.maxWidth, c.maxHeight) { q.place(x, y) }
        }
    }
}

/** Prend le focus quand la surface s'ouvre au clavier ou à la télécommande. */
@Composable
fun firstFocus(): Modifier = Modifier.mainButton()

@Composable
private fun WhoLine(who: Pair<String, String>) {
    val p = LocalCristal.current
    Column(Modifier.fillMaxWidth().padding(bottom = 4.dp).drawBehind { val w = 1.dp.toPx(); drawLine(p.line, Offset(0f, size.height - w / 2), Offset(size.width, size.height - w / 2), w) }.padding(start = 14.dp, end = 14.dp, top = 10.dp, bottom = 13.dp)) {
        KText(who.first, KnStyle.body(16f, 620), maxLines = 1)
        if (who.second.isNotEmpty()) KText(who.second, KnStyle.body(14.5f), color = p.muted, maxLines = 1)
    }
}

/** Une question au milieu : 560 points, 1 120 à la télé ; une feuille au téléphone. [acts] : ses boutons. */
@Composable
fun BoxScope.Dialog(
    shown: Boolean, title: String, onDismiss: () -> Unit, form: Form, modifier: Modifier = Modifier, from: () -> Rect? = { null }, lead: String = "", acts: List<JourneyAct> = emptyList(), bottom: Dp = 0.dp,
    dismissible: Boolean = true, /** Trois boutons sur une ligne. */ tight: Boolean = false, head: (@Composable ColumnScope.() -> Unit)? = null, foot: (@Composable ColumnScope.() -> Unit)? = null, body: (@Composable ColumnScope.() -> Unit)? = null,
) {
    // Un contenu à remplir garde le focus (une touche à donner, un nom, un mot de passe) : jamais le bouton d'emblée.
    val main = acts.indexOfFirst { it.first }.takeIf { it >= 0 } ?: if (body == null) 0 else -1
    if (form == Form.Phone) return Sheet(shown, title, onDismiss, modifier, from, bottom = bottom, dismissible = dismissible) {
        val p = LocalCristal.current
        if (head != null) Column(Modifier.arrives(), content = head)
        KText(title, KnStyle.title(25f), Modifier.arrives(), wrap = Wrap.Balance, title = true)
        if (lead.isNotEmpty()) KText(lead, KnStyle.body(16f), Modifier.arrives(), p.textSecond)
        body?.invoke(this)
        if (acts.isNotEmpty()) Column(Modifier.arrives().padding(top = 4.dp).fillMaxWidth(), Arrangement.spacedBy(10.dp)) {
            acts.forEachIndexed { i, a -> KButton(a.title, a.go, (if (i == main) firstFocus() else Modifier).fillMaxWidth(), a.kind, if (a.kind == Kind.Bare) Scale.Regular else Scale.Large, a.icon, enabled = a.enabled) }
        }
        if (foot != null) Column(Modifier.arrives(), content = foot)
    }
    val tv = form == Form.Tv
    Veil(shown, if (dismissible) onDismiss else null)
    BackHandler(shown && dismissible, onDismiss)
    Tinted(LocalCristal.current.solid) {
        val p = LocalCristal.current
        val shape = CutShape(if (tv) 28.dp else KnTokens.Radius.card)
        Window(shown, modifier.align(Alignment.Center)) { Surface45(shown, Modifier.padding(vertical = 24.dp), from, shape) {
            Column(
                Modifier.semantics { paneTitle = title }.widthIn(max = if (tv) 1120.dp else 560.dp).fillMaxWidth().ground(p.surface, shape, p.line, if (tv) 2.dp else 1.dp)
                    .verticalScroll(rememberScrollState()).focusGroup().padding(horizontal = if (tv) 70.dp else 36.dp).padding(top = if (tv) 64.dp else 34.dp, bottom = if (tv) 50.dp else 28.dp),
            ) {
                if (head != null) Column(Modifier.arrives().padding(bottom = if (tv) 30.dp else 16.dp), content = head)
                KText(title, KnStyle.title(if (tv) 50f else 26f), Modifier.arrives(), wrap = Wrap.Balance, title = true)
                if (lead.isNotEmpty()) KText(lead, KnStyle.body(if (tv) 28f else 16f), Modifier.arrives().padding(top = if (tv) 20.dp else 10.dp), p.textSecond)
                if (body != null) Column(Modifier.arrives().padding(top = if (tv) 30.dp else 18.dp), content = body)
                if (acts.isNotEmpty()) FlowRow(Modifier.arrives().padding(top = if (tv) 40.dp else 26.dp), Arrangement.spacedBy(if (tv) 18.dp else 10.dp), Arrangement.spacedBy(if (tv) 18.dp else 10.dp)) {
                    acts.forEachIndexed { i, a ->
                        val m = if (i == main) firstFocus() else Modifier
                        if (tv) TvButton(a.title, a.go, m, if (a.kind == Kind.Primary) TvLook.Primary else TvLook.Outline, a.icon, enabled = a.enabled) else if (tight) KButton(a.title, a.go, m, a.kind, Scale.Large, a.icon, enabled = a.enabled, text = 16f, padding = if (a.kind == Kind.Bare) 14.dp else 20.dp)
                        else KButton(a.title, a.go, m, a.kind, Scale.Large, a.icon, enabled = a.enabled)
                    }
                }
                if (foot != null) Column(Modifier.arrives().padding(top = if (tv) 34.dp else 18.dp), content = foot)
            }
        } }
    }
}
