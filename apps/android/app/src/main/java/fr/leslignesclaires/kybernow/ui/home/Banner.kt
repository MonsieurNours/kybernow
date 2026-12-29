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
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.ui.cristal.Kind
import fr.leslignesclaires.kybernow.ui.cristal.Form
import androidx.compose.ui.layout.layout
import androidx.compose.foundation.layout.width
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
 * [wide], [other] : la phrase et le second bouton des grands écrans, qui ont la place d'en dire plus.
 */
@Immutable data class Banner(val look: Look, val title: String, val detail: String, val act: StageAct? = null, val close: StageAct? = null, val whole: (() -> Unit)? = null, val wide: Pair<String, String>? = null, val other: StageAct? = null) {
    enum class Look { Update, Working, Failed, Account }
}

/** Les cotes d'un bandeau : téléphone debout, écran large, télé. */
private class BannerSize(val title: Float, val detail: Float, val height: Dp, val gap: Dp, val start: Dp, val end: Dp, val y: Dp, val radius: Dp, val icon: Float)

private val PHONE = BannerSize(15f, 14f, 62.dp, 10.dp, 14.dp, 6.dp, 7.dp, 12.dp, 17f)
private val WIDE = BannerSize(15.5f, 14.5f, 56.dp, 14.dp, 16.dp, 6.dp, 5.dp, 12.dp, 17f)
private val TELE = BannerSize(27f, 23f, 84.dp, 22.dp, 28.dp, 12.dp, 8.dp, 18.dp, 30f)

@Composable
fun BannerView(b: Banner, form: Form, modifier: Modifier = Modifier) {
    val p = LocalCristal.current
    val tv = form == Form.Tv
    val phone = form == Form.Phone
    val z = if (tv) TELE else if (phone) PHONE else WIDE
    // Au téléphone, l'invitation est une seule cible ; ailleurs, elle a son bouton.
    val whole = b.whole.takeIf { phone || form == Form.PhoneLand }
    val act = b.act ?: b.whole?.takeIf { whole == null }?.let { StageAct(b.detail, go = it) }
    val title = if (phone || form == Form.PhoneLand) b.title else b.wide?.first ?: b.title
    val detail = if (b.whole != null && whole == null) b.wide?.second.orEmpty() else if (form == Form.PhoneLand && whole == null || phone && b.look == Banner.Look.Failed) "" else b.detail
    Row(
        modifier.then(if (tv) Modifier else if (whole != null && !phone) Modifier.width(440.dp) else Modifier.fillMaxWidth()).semantics { liveRegion = LiveRegionMode.Polite }
            .ground(p.surface.copy(alpha = 0.86f), CutShape(z.radius), p.lineStrong).heightIn(min = if (form == Form.PhoneLand) 50.dp else z.height).padding(z.start, z.y, z.end, z.y),
        Arrangement.spacedBy(z.gap), Alignment.CenterVertically,
    ) {
        val words = @Composable { m: Modifier ->
            Column(m) {
                KText(title, KnStyle(false, 620, 100f, z.title, 1.3f), wrap = if (phone) Wrap.Balance else Wrap.Pretty, shaded = false)
                if (detail.isNotEmpty()) KText(detail, KnStyle.body(z.detail, if (whole != null) 600 else 400, if (phone && b.close != null && b.act == null && whole == null) 1.25f else 1.3f), wrap = Wrap.Plain, color = if (whole != null) p.accent else p.muted, shaded = false)
            }
        }
        if (whole != null) Pressable(whole, Modifier.weight(1f), align = Alignment.CenterStart, focus = FocusLook()) {
            Row(Modifier.heightIn(min = 50.dp), Arrangement.spacedBy(13.dp), Alignment.CenterVertically) { Picto(Icons.accounts, sideFor(18f), color = p.accent); words(Modifier.weight(1f)) }
        } else {
            BannerMark(b.look, z.icon, tv)
            words(if (tv) Modifier.weight(1f, fill = false).padding(end = 20.dp) else Modifier.weight(1f))
        }
        act?.let { a -> if (tv) TvButton(a.title, a.go, look = TvLook.Action, active = true) else KButton(a.title, a.go, scale = Scale.Small, icon = a.icon, enabled = a.enabled, padding = if (phone) 13.dp else 14.dp, fill = androidx.compose.ui.graphics.Color.Transparent) }
        (b.other.takeIf { !phone && form != Form.PhoneLand } ?: b.close)?.let { a ->
            if (tv) TvButton(a.title, a.go, look = TvLook.Action)
            // Téléphone couché, grands textes : une croix laisse la place au titre.
            else if (phone || whole != null || form == Form.PhoneLand && androidx.compose.ui.platform.LocalDensity.current.fontScale > 1.2f) IconButton(a.icon ?: Icons.non, a.title, a.go, if (phone) Modifier.layout { m, c -> val q = m.measure(c); val l = 6.dp.roundToPx(); layout(q.width - l - 2.dp.roundToPx(), q.height) { q.place(-l, 0) } } else Modifier, text = 14f, radius = 8.dp, color = p.textSecond)
            else KButton(a.title, a.go, kind = Kind.Bare, scale = Scale.Small)
        }
    }
}

/** La marque du bandeau : la flèche d'une mise à jour, la roue, l'alerte. */
@Composable
private fun BannerMark(look: Banner.Look, text: Float, tv: Boolean) {
    val p = LocalCristal.current
    when (look) {
        Banner.Look.Update -> Box(Modifier.size(if (tv) 38.dp else 22.dp).ground(p.fill, if (tv) CutShape(8.dp, 6.dp) else CutShape(5.dp, 6.dp)).drawBehind {
            // Une flèche vers le haut, en deux traits.
            val u = size.width / 22
            val c = Offset(11 * u, 8.55f * u)
            val a = 4.95f * u
            for (s in listOf(-1, 1)) drawLine(p.onFill, c, Offset(c.x + s * a, c.y + a), 2 * u, androidx.compose.ui.graphics.StrokeCap.Square)
        })
        Banner.Look.Working -> {
            val still = LocalReduced.current || LocalFrozen.current != null
            val turn = if (still) null else rememberInfiniteTransition(label = "attente").animateFloat(0f, 360f, infiniteRepeatable(tween(1600, easing = LinearEasing)), label = "attente")
            Picto(Icons.update, sideFor(text), Modifier.graphicsLayer { rotationZ = turn?.value ?: 0f }, p.accent)
        }
        Banner.Look.Failed -> Picto(Icons.non, sideFor(text), color = p.bad)
        Banner.Look.Account -> Picto(Icons.accounts, sideFor(text), color = p.accent)
    }
}
