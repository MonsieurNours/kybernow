package fr.leslignesclaires.kybernow.ui.cristal

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.disabled
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons

/*
 * Les commandes de la télé (cotes de la maquette, 1920 × 1080). Un seul élément tient le focus, grand et clair : fond de
 * givre et encre, ou l'aplat de la teinte pour le bouton principal. Rien d'autre ne brille.
 */

/** Ce qu'il faut faire quand la commande visée disparaît avec le focus ; nul : rien. */
internal val LocalGone = androidx.compose.runtime.staticCompositionLocalOf<(() -> Unit)?> { null }

/** Placé après ce qui tient le focus : il part avant lui, et le voit encore. */
private class Going(val focused: () -> Boolean, val gone: () -> Unit) : androidx.compose.ui.node.ModifierNodeElement<Going.Node>() {
    class Node(var focused: () -> Boolean, var gone: () -> Unit) : Modifier.Node() { override fun onDetach() { if (focused()) gone() } }
    override fun create() = Node(focused, gone)
    override fun update(node: Node) { node.focused = focused; node.gone = gone }
    override fun equals(other: Any?) = other is Going && other.gone === gone
    override fun hashCode() = gone.hashCode()
}

/** Une commande qui prend le focus de la télécommande. Grisée ([enabled] faux), elle le garde si elle l'a (« Connexion… »), sans rien faire ; sinon il ne s'y pose pas. [grow] : ce qu'elle grandit ; appui long : [onLong]. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun TvPressable(onClick: () -> Unit, modifier: Modifier = Modifier, grow: Float = 1f, label: String? = null, enabled: Boolean = true, onLong: (() -> Unit)? = null, selected: Boolean? = null, inert: Boolean = false, onFocus: ((Boolean) -> Unit)? = null, content: @Composable (Boolean) -> Unit) {
    val i = remember { MutableInteractionSource() }
    // Pas la source d'interactions : un focus demandé dès la première image lui échappe.
    var focused by remember { mutableStateOf(false) }
    val still = LocalReduced.current || LocalFrozen.current != null
    val gone = LocalGone.current
    val s by animateFloatAsState(if (focused) grow else 1f, if (still) snap() else tween(320, easing = KnTokens.Curves.out), label = "foyer")
    if (onFocus != null) androidx.compose.runtime.LaunchedEffect(focused) { onFocus(focused) }
    val under = covered()
    Box(
        modifier.graphicsLayer { scaleX = s; scaleY = s }.remembered().onFocusChanged { focused = it.isFocused }.focusProperties { if (!enabled && !focused) canFocus = false }
            .combinedClickable(i, null, role = Role.Button, onLongClick = onLong?.let { { if (enabled && !under()) it() } }, onClick = { if (enabled && !under()) onClick() })
            .semantics { if (label != null) contentDescription = label; if (selected != null) this.selected = selected; if (inert || !enabled) disabled() }
            .then(if (gone != null) Going({ focused }, gone) else Modifier),
        propagateMinConstraints = true,
    ) { content(focused) }
}

/** Les quatre façons d'un bouton de télé. */
enum class TvLook(val height: Dp, val text: Float, val weight: Int, val padding: Dp) {
    Outline(84.dp, 30f, 600, 34.dp), Primary(84.dp, 30f, 600, 48.dp),
    /** En haut de l'écran, sans contour. */
    Action(64.dp, 25f, 550, 24.dp),
    /** Un choix d'une rangée ; celui qui est pris a un contour. */
    Choice(68.dp, 27f, 600, 24.dp),
}

@Composable
fun TvButton(title: String, onClick: () -> Unit, modifier: Modifier = Modifier, look: TvLook = TvLook.Outline, icon: String? = null, active: Boolean = false, enabled: Boolean = true, label: String? = null, text: Float = look.text, padding: Dp = look.padding, height: Dp = look.height, onFocus: ((Boolean) -> Unit)? = null) {
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    TvPressable(onClick, modifier, if (look == TvLook.Primary) 1.04f else 1f, label, enabled, selected = if (look == TvLook.Choice) active else null, onFocus = onFocus) { focused ->
        val primary = look == TvLook.Primary
        val ink = when {
            !enabled -> if (focused) p.muted else p.faint
            focused -> if (primary) p.onFill else Color(0xFF05070A)
            look == TvLook.Action && !active -> p.textSecond
            look == TvLook.Choice && !active -> p.muted
            else -> p.text
        }
        val fill by animateColorAsState(if (!focused || !enabled) Color.Transparent else if (primary) p.fill else p.text, if (still) snap() else tween(200), label = "foyer")
        val outline = if (focused) !enabled else look == TvLook.Outline || primary || active
        Row(
            Modifier.ground(fill, CutShape(12.dp, if (primary && focused && enabled) 20.2.dp else 0.dp), if (outline) (if (focused) p.text else if (enabled) p.lineStrong else p.line) else Color.Unspecified, 2.dp)
                .heightIn(min = height).padding(horizontal = padding),
            Arrangement.spacedBy(14.dp, Alignment.CenterHorizontally), Alignment.CenterVertically,
        ) {
            if (icon != null) Picto(icon, sideFor(text), color = ink)
            KText(title, KnStyle.body(text, look.weight), color = ink, maxLines = 1, shaded = !focused || !enabled)
        }
    }
}

/** Une touche de la télécommande dans une légende. */
@Composable
fun TvKey(icon: String?, side: Dp = 26.4.dp, hold: Boolean = false) {
    val p = LocalCristal.current
    Box(Modifier.size(40.dp).ground(p.relief, CutShape(9.dp), p.lineStrong, 2.dp), Alignment.Center) {
        if (icon != null) Picto(icon, side, color = p.muted) else Box(Modifier.size(15.dp).drawBehind {
            drawCircle(p.muted)
            // Maintenir : un anneau autour du point.
            if (hold) drawCircle(p.muted, size.width / 2 + 5.dp.toPx(), style = Stroke(2.dp.toPx()))
        })
    }
}

/** La légende du bas : ce que font les touches. [hold] : ce que fait un appui long. */
@Composable
fun TvLegend(modifier: Modifier = Modifier, hold: String? = null) {
    val t = texts()
    val p = LocalCristal.current
    val s = KnStyle.body(24f)
    Row(modifier, Arrangement.spacedBy(36.dp), Alignment.CenterVertically) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) { TvKey(Icons.retour); TvKey(Icons.suite) }
            KText(t.link("tv.hints.move"), s, color = p.muted, spoken = "")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { TvKey(null); KText(t.link("tv.hints.select"), s, color = p.muted, spoken = "") }
        if (hold != null) Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { TvKey(null, hold = true); KText(hold, s, color = p.muted, spoken = "") }
    }
}
