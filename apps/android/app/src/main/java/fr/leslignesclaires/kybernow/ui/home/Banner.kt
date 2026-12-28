package fr.leslignesclaires.kybernow.ui.home

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.FocusLook
import fr.leslignesclaires.kybernow.ui.cristal.IconButton
import fr.leslignesclaires.kybernow.ui.cristal.KButton
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.LocalTv
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Pressable
import fr.leslignesclaires.kybernow.ui.cristal.Scale
import fr.leslignesclaires.kybernow.ui.cristal.TvButton
import fr.leslignesclaires.kybernow.ui.cristal.TvLook
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.sideFor

/**
 * Le bandeau de l'ordinateur choisi, un seul à la fois : une mise à jour de sa Station, son avancée ou son échec, ou
 * l'invitation à connecter un compte. [whole] : toute la phrase se touche ; [close] : la croix.
 */
@Immutable data class Banner(val look: Look, val title: String, val detail: String, val act: StageAct? = null, val close: StageAct? = null, val whole: (() -> Unit)? = null) {
    enum class Look { Update, Working, Failed, Account }
}

@Composable
fun BannerView(b: Banner, modifier: Modifier = Modifier, phone: Boolean = false) {
    val p = LocalCristal.current
    val tv = LocalTv.current
    val k = if (tv) 1.75f else 1f
    val text = if (phone) 15f else 15.5f * k
    Row(
        modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }.ground(p.surface.copy(alpha = 0.86f), CutShape((12 * k).dp), p.lineStrong)
            .heightIn(min = if (phone) 62.dp else (56 * k).dp).padding(start = if (phone) 14.dp else (16 * k).dp, end = (6 * k).dp, top = if (phone) 7.dp else (5 * k).dp, bottom = if (phone) 7.dp else (5 * k).dp),
        Arrangement.spacedBy(if (phone) 10.dp else (14 * k).dp), Alignment.CenterVertically,
    ) {
        val words = @Composable { m: Modifier ->
            Column(m) {
                KText(b.title, KnStyle(false, 620, 100f, text, 1.3f), wrap = if (phone) Wrap.Balance else Wrap.Pretty, shaded = false)
                if (b.detail.isNotEmpty()) KText(b.detail, KnStyle.body(if (phone) 14f else 14.5f * k, if (b.whole != null) 600 else 400, if (phone && b.detail.length > 40) 1.25f else 1.3f), color = if (b.whole != null) p.accent else p.muted, shaded = false)
            }
        }
        val whole = b.whole
        if (whole != null) Pressable(whole, Modifier.weight(1f), align = Alignment.CenterStart, focus = FocusLook()) {
            Row(Modifier.heightIn(min = 50.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) { Picto(Icons.accounts, sideFor(18f), color = p.accent); words(Modifier.weight(1f)) }
        } else {
            BannerMark(b.look, k)
            words(Modifier.weight(1f))
        }
        b.act?.let { a -> if (tv) TvButton(a.title, a.go, look = TvLook.Choice, active = true) else KButton(a.title, a.go, scale = Scale.Small, icon = a.icon, enabled = a.enabled, padding = if (phone) 13.dp else 14.dp, fill = androidx.compose.ui.graphics.Color.Transparent) }
        b.close?.let { a -> if (tv) TvButton(a.title, a.go, look = TvLook.Choice) else IconButton(a.icon ?: Icons.non, a.title, a.go, if (phone) Modifier.offset(x = (-6).dp).padding(end = 0.dp) else Modifier, text = 14f, radius = 8.dp, color = p.textSecond) }
    }
}

/** La marque du bandeau : la flèche d'une mise à jour, la roue, l'alerte. */
@Composable
private fun BannerMark(look: Banner.Look, k: Float) {
    val p = LocalCristal.current
    when (look) {
        Banner.Look.Update -> Box(Modifier.size((22 * k).dp).ground(p.fill, CutShape((5 * k).dp, (6 * k).dp)).drawBehind {
            // Une flèche vers le haut, en deux traits.
            val u = size.width / 22
            val c = Offset(11 * u, 8.55f * u)
            val a = 4.95f * u
            for (s in listOf(-1, 1)) drawLine(p.onFill, c, Offset(c.x + s * a, c.y + a), 2 * u, androidx.compose.ui.graphics.StrokeCap.Square)
        })
        Banner.Look.Working -> {
            val still = LocalReduced.current || LocalFrozen.current != null
            val turn = if (still) null else rememberInfiniteTransition(label = "attente").animateFloat(0f, 360f, infiniteRepeatable(tween(1600, easing = LinearEasing)), label = "attente")
            Picto(Icons.update, sideFor(17f * k), Modifier.graphicsLayer { rotationZ = turn?.value ?: 0f }, p.accent)
        }
        Banner.Look.Failed -> Picto(Icons.alerte, sideFor(17f * k), color = p.bad)
        Banner.Look.Account -> Picto(Icons.accounts, sideFor(18f * k), color = p.accent)
    }
}
