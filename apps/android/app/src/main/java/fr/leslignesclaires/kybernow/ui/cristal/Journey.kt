package fr.leslignesclaires.kybernow.ui.cristal

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import fr.leslignesclaires.kybernow.block.BlockPlace
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons

/**
 * Les cinq formes d'une page : téléphone debout ou couché, tablette couchée ou debout, télé. Choisies d'après la place,
 * jamais d'après l'appareil : une fenêtre DeX étroite est un téléphone, un pliant ouvert est une tablette.
 */
enum class Form {
    Phone, PhoneLand, Tablet, TabletPortrait, Tv;

    companion object {
        fun of(width: Dp, height: Dp, tv: Boolean) = when {
            tv -> Tv
            height < 520.dp && width > height -> PhoneLand
            width < 600.dp -> Phone
            width >= height -> Tablet
            else -> TabletPortrait
        }
    }
}

/** Où se tient le bloc à côté d'une page : grand, petit, ou celui de l'accueil. */
enum class JourneyBlock { Large, Small }

/** Sa place. [top] : la barre d'état ; au téléphone, le bloc la suit comme le texte, pour que l'un ne remonte pas sur l'autre. */
fun Form.blockPlace(b: JourneyBlock, width: Double, height: Double, top: Dp = 47.dp): BlockPlace {
    fun p(x: Double, y: Double, s: Double) = BlockPlace(x, y, s)
    val large = b == JourneyBlock.Large
    return when (this) {
        Form.Phone -> (if (large) p(195.0, 214.0, 206.0) else p(195.0, 134.0, 104.0)).let { it.copy(x = width / 2, y = it.y + barShift(top).value) }
        Form.PhoneLand -> if (large) p(166.0, height / 2 + 1, 214.0) else p(120.0, height / 2 + 1, 140.0)
        Form.Tablet -> (if (large) p(276.0, 404.0, 360.0) else p(214.0, 404.0, 280.0)).let { it.copy(x = it.x + tabletSide(width), y = height / 2 - 6) }
        Form.TabletPortrait -> (if (large) p(410.0, 330.0, 380.0) else p(410.0, 210.0, 220.0)).copy(x = width / 2)
        Form.Tv -> if (large) p(440.0, 548.0, 600.0) else p(400.0, 548.0, 480.0)
    }
}

/** Une fenêtre plus large que la maquette : la page reste au milieu. */
private fun tabletSide(width: Double) = ((width - 1280) / 2).coerceAtLeast(0.0)

/** Le clavier est ouvert, et le bloc s'est effacé : la page prend sa place. */
val LocalTyping = staticCompositionLocalOf { false }

/** Un titre qui dépasse d'un rien, arrondis compris, ne passe pas à la ligne pour autant. */
private val roomy = Modifier.layout { m, c -> val q = m.measure(c.copy(maxWidth = c.maxWidth + 4.dp.roundToPx())); layout(q.width.coerceAtMost(c.maxWidth), q.height) { q.place(0, 0) } }

/** De combien une page descend, ou remonte, avec la barre d'état : celle des maquettes en fait 47. */
fun barShift(top: Dp) = (top - 47.dp).coerceAtLeast((-20).dp)

/** Un bouton d'une page. */
@Immutable data class JourneyAct(val title: String, val kind: Kind = Kind.Outline, val icon: String? = null, val enabled: Boolean = true,
    /** Il a le focus d'office : « Annuler » d'une question qui retire quelque chose (un OK de trop ne retire rien), ou l'action d'une fenêtre qui a aussi d'autres commandes. */
    val first: Boolean = false, val go: () -> Unit,
)

/** De qui parle la page : « PC du bureau », et son voyant. */
@Immutable data class Who(val name: String, val dot: Dot = Dot.Warning)

/**
 * Une page à une seule idée, à côté du bloc : un titre, une phrase, un contenu, ses boutons. Connexion, échecs, ajout,
 * comptes, bienvenue et prêt la suivent toutes, dans leurs cinq formes. [back] : « Retour », en haut. [foot] : un lien
 * discret au bout, dernière commande de la rangée à la télé et au téléphone couché. [tight] : un contenu qui garde déjà sa place (les étapes) : les boutons le suivent de près. [high] : à la télé, la page commence là au lieu de se tenir au milieu. [bars] : ce que couvre le système.
 */
@Composable
fun Journey(
    form: Form, title: String, modifier: Modifier = Modifier, who: Who? = null, lead: String = "", small: Boolean = false, alone: Boolean = false, big: Boolean = false,
    acts: List<JourneyAct> = emptyList(), back: (() -> Unit)? = null, foot: Pair<String, () -> Unit>? = null, top: Dp = 0.dp, bottom: Dp = 0.dp, start: Dp = 0.dp, end: Dp = 0.dp,
    width: Dp = 0.dp, tight: Boolean = false, wrapTitle: Wrap = Wrap.Balance, focusFirst: Boolean = true, high: Dp? = null, titleSize: Float? = null, footer: (@Composable ColumnScope.() -> Unit)? = null, body: (@Composable ColumnScope.() -> Unit)? = null,
) {
    val t = texts()
    val p = LocalCristal.current
    val first = remember { FocusRequester() }
    val tv = form == Form.Tv
    if (tv && focusFirst) ArrivalFocus(first, title)
    val phone = form == Form.Phone
    val alone = alone || LocalTyping.current
    val side = tabletSide(width.value.toDouble()).dp
    // Le haut et le bas de la colonne, comme la maquette ; sur un vrai appareil, jamais sous les barres du système.
    val pad = when (form) {
        Form.Phone -> Frame(22.dp, 22.dp, (if (alone) 108.dp else if (small) 212.dp else 338.dp) + barShift(top), maxOf(34.dp, bottom + 14.dp))
        Form.PhoneLand -> Frame(maxOf(if (alone) 56.dp else if (small) 236.dp else 326.dp, start + 16.dp), maxOf(56.dp, end + 16.dp), maxOf(40.dp, top + 8.dp), maxOf(16.dp, bottom + 8.dp))
        Form.Tablet -> Frame((if (alone) 120.dp else if (small) 400.dp else 520.dp) + side, 52.dp + side, maxOf(50.dp, top + 24.dp), maxOf(24.dp, bottom + 8.dp))
        Form.TabletPortrait -> Frame(80.dp, 80.dp, if (alone) 120.dp else if (small) 360.dp else 560.dp, maxOf(70.dp, bottom + 24.dp))
        Form.Tv -> Frame(if (alone) 110.dp else if (small) 740.dp else 850.dp, 110.dp, high ?: 60.dp, if (high != null) 0.dp else 60.dp)
    }
    Box(modifier.fillMaxSize().semantics { paneTitle = title }) {
        val upper = phone || form == Form.TabletPortrait
        Held(title) { Column(
            // Le clavier ouvert, la page se tient au-dessus de lui, et défile s'il le faut : le champ reste visible.
            // À la télé, une longue liste défile sous la télécommande ; sinon la page se tient au milieu.
            Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState()).then(if (tv) Modifier.heightIn(min = 1080.dp) else Modifier).padding(pad.start, pad.top, pad.end, pad.bottom),
            if (upper || high != null) Arrangement.Top else Arrangement.Center,
        ) {
            if (who != null) Row(Modifier.padding(bottom = if (tv) 18.dp else 12.dp), Arrangement.spacedBy(if (tv) 16.dp else 10.dp), Alignment.CenterVertically) {
                val s = if (tv) 28f else 16f
                StateDot(who.dot, s)
                KText(who.name, KnStyle.body(s, 600))
            }
            val size = titleSize ?: when (form) { Form.Phone -> if (big) 34f else 29f; Form.PhoneLand -> 28f; Form.Tablet, Form.TabletPortrait -> if (big) 54f else 44f; Form.Tv -> if (big) 92f else 72f }
            KText(title, KnStyle.title(size, if (phone) 1.08f else 1.04f, if (tv) -0.03f else -0.028f), Modifier.offset(x = if (phone) 0.dp else (-size * 0.03f).dp).then(if (tv) roomy else Modifier), wrap = wrapTitle, title = true)
            if (lead.isNotEmpty()) {
                val s = when (form) { Form.Phone -> if (big) 17f else 16f; Form.PhoneLand -> 15.5f; Form.Tablet, Form.TabletPortrait -> if (big) 20f else 17.5f; Form.Tv -> 31f }
                val space = when (form) { Form.Phone -> 10.dp; Form.PhoneLand -> 8.dp; Form.Tv -> 22.dp; else -> 14.dp }
                KText(lead, KnStyle.body(s), Modifier.padding(top = space).widthIn(max = chars(if (tv) 52 else 56, s)), if (p.overPicture) p.text else p.textSecond)
            }
            if (body != null) Column(Modifier.padding(top = if (tight) (if (tv) 34.dp else if (phone) 18.dp else 20.dp) else when (form) { Form.Phone -> 18.dp; Form.PhoneLand -> 12.dp; Form.Tv -> 34.dp; else -> 24.dp }).zIndex(1f).fillMaxWidth(), content = body)
            if (phone && !tight) androidx.compose.foundation.layout.Spacer(Modifier.weight(1f))
            // À la télé et au téléphone couché, le lien du bout est la dernière commande de la rangée.
            val aside = foot.takeIf { tv || form == Form.PhoneLand }
            if (acts.isNotEmpty() || aside != null) {
                if (phone) Column(Modifier.padding(top = if (tight) 26.dp else 14.dp).fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    for (a in acts) KButton(a.title, a.go, Modifier.fillMaxWidth(), a.kind, if (a.kind == Kind.Bare) Scale.Regular else Scale.Large, a.icon, enabled = a.enabled, height = if (a.kind == Kind.Bare) 46.dp else 52.dp, padding = 14.dp)
                } else FlowRow(
                    Modifier.padding(top = if (tight) 12.dp else when (form) { Form.PhoneLand -> 14.dp; Form.Tv -> 44.dp; else -> 28.dp }),
                    Arrangement.spacedBy(when (form) { Form.PhoneLand -> 8.dp; Form.Tv -> 18.dp; else -> 10.dp }), Arrangement.spacedBy(if (tv) 18.dp else 8.dp), itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    val main = acts.indexOfFirst { it.first }.coerceAtLeast(0)
                    acts.forEachIndexed { i, a ->
                        val m = if (i == main) Modifier.focusRequester(first) else Modifier
                        if (tv) TvButton(a.title, a.go, m, if (a.kind == Kind.Primary) TvLook.Primary else if (a.kind == Kind.Bare) TvLook.Action else TvLook.Outline, a.icon, enabled = a.enabled)
                        else if (form == Form.PhoneLand) KButton(a.title, a.go, m, a.kind, Scale.Regular, a.icon, enabled = a.enabled, padding = 16.dp)
                        else KButton(a.title, a.go, m, a.kind, if (a.kind == Kind.Bare) Scale.Regular else Scale.Large, a.icon, enabled = a.enabled)
                    }
                    if (aside != null) { if (tv) TvButton(aside.first, aside.second, look = TvLook.Action) else KButton(aside.first, aside.second, kind = Kind.Bare) }
                }
            }
            footer?.invoke(this)
            if (foot != null && !tv && form != Form.PhoneLand) {
                val s = if (phone) 14.5f else 15.5f
                Pressable(foot.second, Modifier.padding(top = if (phone) 10.dp else 18.dp).align(if (phone) Alignment.CenterHorizontally else Alignment.Start), focus = FocusLook()) {
                    Box(Modifier.heightIn(min = 44.dp), Alignment.Center) { KText(foot.first, KnStyle.body(s, 600), color = p.accent) }
                }
            }
        } }
        // À la télé, Retour est sur la télécommande : la page le rappelle, sans prendre le focus.
        if (back != null && tv) Row(Modifier.offset(76.dp, 44.dp).heightIn(min = 68.dp).padding(start = 14.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) { TvKey(Icons.retour, 23.8.dp); KText(t.link("start.common.back"), KnStyle.body(26f), color = p.textSecond, spoken = "") }
        if (back != null && !tv) KButton(
            t.link("start.common.back"), back, Modifier.offset(if (phone) maxOf(8.dp, start) else maxOf(26.dp, start + 8.dp), when (form) { Form.Phone -> 48.dp + (top - 47.dp).coerceAtLeast((-20).dp); Form.TabletPortrait -> 56.dp; Form.PhoneLand -> maxOf(8.dp, top); else -> maxOf(24.dp, top) }),
            Kind.Bare, icon = Icons.retour, iconText = 13.5f,
        )
    }
}

private class Frame(val start: Dp, val end: Dp, val top: Dp, val bottom: Dp)

/** Une liste à puces carrées : ce qu'il faut vérifier. */
@Composable
fun Checks(title: String, lines: List<String>, tv: Boolean = LocalTv.current) {
    val p = LocalCristal.current
    val s = if (tv) 28f else 16f
    KText(title, KnStyle.body(s, 600), Modifier.padding(bottom = if (tv) 14.dp else 9.dp))
    Column(verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 7.dp)) {
        for (l in lines) Row {
            androidx.compose.foundation.layout.Spacer(Modifier.padding(start = 1.dp, top = if (tv) 11.2.dp else 6.4.dp, end = if (tv) 16.dp else 10.dp).size(if (tv) 19.dp else 11.dp).ground(androidx.compose.ui.graphics.Color.Transparent, CutShape(2.dp), p.muted, if (tv) 2.dp else 1.dp))
            KText(l, KnStyle.body(s))
        }
    }
}

