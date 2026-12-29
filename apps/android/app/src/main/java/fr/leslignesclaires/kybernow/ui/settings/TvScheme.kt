package fr.leslignesclaires.kybernow.ui.settings

import android.text.format.DateUtils
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.dp
import fr.leslignesclaires.kybernow.model.LastSession
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.Cristal
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.LocalFrozen
import fr.leslignesclaires.kybernow.ui.cristal.LocalReduced
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.Texts
import fr.leslignesclaires.kybernow.ui.cristal.knPath
import fr.leslignesclaires.kybernow.ui.cristal.texts
import java.util.Locale

/** Ce que le schéma sait de l'ordinateur et de l'app, au-delà des réglages. */
class SchemeFacts(val asleep: Boolean = false, val last: LastSession? = null, val station: String = "", val link: String = "")

/**
 * Le schéma d'une rubrique, à la télé (docs/refonte-0.90/cristal/suite.js, `SCTV` : 1010 × 568). Toujours la même coupe à
 * 45° : l'ordinateur en haut à gauche, la télé en bas à droite ; plein, allumé ; creux, éteint ; la teinte, ce qui passe de
 * l'un à l'autre. [seen] : le choix visé, montré avant d'être pris.
 */
@Composable
internal fun TvScheme(room: Section, all: List<Section>, name: String, facts: SchemeFacts, aimed: Setting?, seen: Int) {
    val t = texts()
    val p = LocalCristal.current
    val still = LocalReduced.current || LocalFrozen.current != null
    val run = if (still) null else rememberInfiniteTransition(label = "chemin").animateFloat(20f, 0f, infiniteRepeatable(tween(1400, easing = LinearEasing)), "chemin")
    val upper = remember { Path() }
    // « Applications » a une ligne par appareil (« ouvrir:… ») : celle qu'on vise, sinon la première.
    fun Setting.of(id: String) = this.id.substringBefore(':') == id
    fun setting(id: String) = aimed?.takeIf { it.of(id) } ?: all.firstNotNullOfOrNull { s -> s.settings.firstOrNull { it.of(id) } }
    fun at(id: String): Int = if (aimed?.of(id) == true && seen >= 0 && aimed.control is Control.Choice) seen else (setting(id)?.control as? Control.Choice)?.at ?: 0
    fun word(id: String): String = (setting(id)?.control as? Control.Choice)?.options?.getOrNull(at(id))?.name.orEmpty()
    fun on(id: String) = (setting(id)?.control as? Control.Switch)?.on == true
    val d = scheme(room.id, t, facts, ::at, ::word, ::on, setting("manette") != null, remember { val n = System.currentTimeMillis(); DateUtils.getRelativeTimeSpanString(n, n, DateUtils.DAY_IN_MILLIS).toString() })
    Box(Modifier.fillMaxSize()) {
        Canvas(Modifier.fillMaxSize()) {
            val k = size.width / 1010f
            // Les deux moitiés, chacune son dégradé.
            drawRect(p.band)
            drawRect(Brush.linearGradient(0f to lerp(p.band, p.fill, 0.38f), 0.72f to lerp(p.band, p.fill, 0.09f), start = Offset(size.width, size.height), end = Offset(size.width * 0.22f, 0f)))
            upper.upperSide(size.width, size.height, 793f * k)
            clipPath(upper) { drawRect(Brush.linearGradient(0f to lerp(p.band, p.plaster, 0.15f), 0.66f to p.band, start = Offset.Zero, end = Offset(size.width * 0.78f, size.height))) }
            scale(k, k, Offset.Zero) {
                drawLine(p.beam.copy(alpha = 0.25f), Offset(793f, 0f), Offset(225f, 568f), 9f)
                drawLine(p.beam, Offset(793f, 0f), Offset(225f, 568f), 2f)
                d.draw(this, Pen(p, run?.value ?: 0f))
            }
        }
        // Les mots : ceux de l'app, à la taille de texte de l'appareil.
        for (w in d.words) KText(
            w.text, KnStyle.body(28f, if (w.strong) 600 else 500, 1.2f),
            when (w.align) { -1 -> Modifier.offset(w.x.dp, (w.y - 27).dp); 0 -> Modifier.offset((w.x - 170).dp, (w.y - 27).dp).width(340.dp); else -> Modifier.offset((w.x - 620).dp, (w.y - 27).dp).width(620.dp) },
            if (w.quiet) Color(0xFFA9B7BF) else if (w.strong) p.text else p.textSecond, align = w.align, maxLines = 1, spoken = "", shaded = false,
        )
        if (room.id == "maj") { Mark(221.dp, Modifier.offset(80.dp, 104.dp), link = false); Mark(221.dp, Modifier.offset(712.dp, 232.dp)) }
        KText(name, KnStyle.body(29f, 620, 1.2f), Modifier.padding(start = 30.dp, top = 26.dp), p.text, maxLines = 1, spoken = "", shaded = false)
        if (room.id != "videos" && room.id != "invites" && room.id != "pret") KText(t.settings("tv.thisTv"), KnStyle.body(29f, 620, 1.2f), Modifier.align(Alignment.BottomEnd).padding(30.dp, 26.dp), p.text, spoken = "", shaded = false)
    }
}

/** Un mot du schéma : sa ligne de base, et son côté (−1 à gauche, 0 au milieu, 1 à droite). */
private class Word(val x: Float, val y: Float, val text: String, val align: Int = -1, val strong: Boolean = false, val quiet: Boolean = false)
private class Drawing(val words: List<Word>, val draw: DrawScope.(Pen) -> Unit)

private val PC = floatArrayOf(56f, 110f, 344f, 206f)
private val TV = floatArrayOf(610f, 262f, 344f, 206f)

/** Les traits d'un schéma, d'après ses classes : `s-c` le cadre, `s-l` allumé, `s-n` éteint, `s-so` plein, `s-v` creux… */
private class Pen(val p: Cristal, val run: Float) {
    private val frame = p.muted
    fun DrawScope.box(x: Float, y: Float, w: Float, h: Float, fill: Color? = null, line: Color? = null, width: Float = 1.2f) {
        if (fill != null) drawRect(fill, Offset(x, y), Size(w, h))
        if (line != null) drawRect(line, Offset(x, y), Size(w, h), style = Stroke(width))
    }
    /** Un écran et son pied ; [inside] dessine dedans, depuis son coin. */
    fun DrawScope.screen(r: FloatArray, lit: Boolean, inside: (DrawScope.(Float, Float) -> Unit)? = { w, h -> picture(2.5f, 2.5f, w - 5, h - 5) }) = translate(r[0], r[1]) {
        val (w, h) = r[2] to r[3]
        box(0f, 0f, w, h, p.surface, frame, 1.5f)
        box(2.5f, 2.5f, w - 5, h - 5, line = if (lit) frame else p.lineStrong)
        inside?.invoke(this, w, h)
        val foot = Path().apply { moveTo(w / 2 - 3, h); lineTo(w / 2 + 3, h); lineTo(w / 2 + 3, h + 5); lineTo(w / 2 + 9, h + 5); lineTo(w / 2 + 9, h + 7.5f); lineTo(w / 2 - 9, h + 7.5f); lineTo(w / 2 - 9, h + 5); lineTo(w / 2 - 3, h + 5); close() }
        drawPath(foot, p.surface); drawPath(foot, frame, style = Stroke(1.5f))
    }
    /** Une image : un ciel, deux monts, un soleil carré. */
    fun DrawScope.picture(x: Float, y: Float, w: Float, h: Float) {
        drawRect(p.accent.copy(alpha = 0.26f), Offset(x, y), Size(w, h))
        drawPath(Path().apply { moveTo(x, y + h); relativeLineTo(w * 0.32f, -h * 0.5f); relativeLineTo(w * 0.2f, h * 0.28f); relativeLineTo(w * 0.18f, -h * 0.22f); lineTo(x + w, y + h); close() }, p.accent.copy(alpha = 0.52f))
        drawRect(p.accent, Offset(x + w * 0.7f, y + h * 0.18f), Size(h * 0.18f, h * 0.18f))
    }
    /** Un chemin en pointillés. [off] : rien n'y passe ; [thin] : le son. */
    fun DrawScope.way(x0: Float, y0: Float, x1: Float, y1: Float, off: Boolean = false, thin: Boolean = false, back: Boolean = false) =
        drawLine(if (off) p.faint else p.accent.copy(alpha = if (thin) 0.75f else 1f), Offset(x0, y0), Offset(x1, y1), if (thin) 3f else 4f, StrokeCap.Butt, PathEffect.dashPathEffect(if (off) floatArrayOf(2f, 14f) else floatArrayOf(6f, 14f), if (off) 0f else if (back) -run else run))
    fun DrawScope.solid(x: Float, y: Float, w: Float, h: Float) = box(x, y, w, h, p.accent)
    fun DrawScope.plain(x: Float, y: Float, w: Float, h: Float) = box(x, y, w, h, p.muted)
    fun DrawScope.hollow(x: Float, y: Float, w: Float, h: Float) = box(x, y, w, h, line = p.faint)
    fun DrawScope.big(x: Float, y: Float, k: Float, draw: DrawScope.() -> Unit) = withTransform({ translate(x, y); scale(k, k, Offset.Zero) }) { draw() }
    fun DrawScope.moon() = drawPath(knPath("M7 3a7.5 7.5 0 1 1-7-10a6 6 0 0 0 7 10z"), p.muted)
    fun DrawScope.cross() { drawLine(p.bad, Offset(-5f, -5f), Offset(5f, 5f), 2f); drawLine(p.bad, Offset(5f, -5f), Offset(-5f, 5f), 2f) }
    fun DrawScope.person(there: Boolean) {
        val body = knPath("M-8 17v-4a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v4z")
        if (there) { drawCircle(p.textSecond, 4.6f, Offset.Zero); drawPath(body, p.textSecond) }
        else { drawCircle(p.faint, 4.6f, Offset.Zero, style = Stroke(1.4f)); drawPath(body, p.faint, style = Stroke(1.4f)) }
    }
    fun DrawScope.key() { drawCircle(p.accent, 4f, Offset(-8f, 0f), style = Stroke(2.2f)); drawPath(knPath("M-4 0h11v4M3 0v3"), p.accent, style = Stroke(2.2f)) }
    fun DrawScope.waves() = repeat(3) { i -> drawPath(knPath("M${i * 6} ${-4 - i * 3}q${4 + i * 2} ${4 + i * 3} 0 ${8 + i * 6}"), p.accent.copy(alpha = 1 - i * 0.26f), style = Stroke(1.8f)) }
    fun DrawScope.sign(icon: String, x: Float, y: Float, side: Float) = translate(x, y) { scale(side / 24f, side / 24f, Offset.Zero) { drawPath(knPath(icon), p.accent, style = Stroke(1.6f * 24f / side * 2f)) } }
}

private fun Double.ms() = String.format(Locale.getDefault(), "%.1f ms", this)

private fun scheme(id: String, t: Texts, f: SchemeFacts, at: (String) -> Int, word: (String) -> String, on: (String) -> Boolean, pads: Boolean, today: String): Drawing {
    fun s(k: String) = t.settings("scene.$k")
    return when (id) {
        "son" -> {
            val ways = (0..4).indexOfFirst { t.settings("value.voies.$it") == word("voies") }.coerceAtLeast(0)
            val far = ways == 4
            val n = intArrayOf(6, 2, 6, 8, 0)[ways]
            Drawing(listOfNotNull(Word(56f, 372f, s(if (far) "son" else "muet"), quiet = true), if (far) null else Word(954f, 208f, s("son") + " · " + word("voies"), 1, true))) { pen ->
                with(pen) {
                    screen(PC, true); screen(TV, true)
                    if (far) big(430f, 210f, 2.2f) { waves() } else way(412f, 236f, 598f, 344f)
                    listOf(586 to 300, 978 to 300, 782 to 236, 586 to 420, 978 to 420, 660 to 520, 904 to 520, 782 to 520).take(n).forEach { (x, y) -> solid(x - 9f, y - 9f, 18f, 18f) }
                }
            }
        }
        "commandes" -> {
            val lines = listOfNotNull(
                Triple(Icons.tv, t.settings("tv.cmd.0"), t.settings(if (on("telesouris")) "tv.cmd.1" else "tv.cmd.2")),
                if (pads) Triple(Icons.pad, t.settings("tv.cmd.3"), if (at("manette") == 0) s("recus.manette.2") else word("manette")) else null,
                Triple(Icons.clavier, t.settings("tv.cmd.4"), s("recus.immersif.1")),
            )
            Drawing(lines.flatMapIndexed { i, (_, a, b) -> listOf(Word(56f, 177f + i * 112, b, strong = true), Word(868f, 177f + i * 112, a, 1)) }) { pen ->
                with(pen) { lines.forEachIndexed { i, l -> val y = 168f + i * 112; way(652f, y, 446f, y, back = true); sign(l.first, 892f, y - 31, 62.4f) } }
            }
        }
        // Le chemin de la dernière session ; ses étapes une à une ne sont montrées que pendant une session.
        "connexion" -> Drawing(listOfNotNull(f.last?.let { Word(954f, 222f, it.median.ms() + " · " + s("mediane"), 1, true) })) { pen ->
            with(pen) { screen(PC, true); screen(TV, true); way(412f, 236f, 598f, 344f) }
        }
        "ecrans" -> {
            val bare = at("virtuel") == 2
            val near = at("sonpc") == 2
            Drawing((if (bare) emptyList() else listOf(Word(56f, 252f, s("eteints"), quiet = true), Word(56f, 466f, s("cree"), strong = true))) + if (near) emptyList() else listOf(Word(954f, 222f, s("son"), 1, true))) { pen ->
                with(pen) {
                    for (x in listOf(56f, 240f)) screen(floatArrayOf(x, 100f, 164f, 100f), bare, if (bare) ({ _, _ -> picture(2.5f, 2.5f, 159f, 95f) }) else null)
                    if (bare) way(420f, 170f, 598f, 330f) else { box(56f, 292f, 210f, 130f, p.surface, p.muted, 1.5f); picture(59f, 295f, 204f, 124f); way(284f, 358f, 596f, 358f) }
                    screen(TV, true)
                    if (!near) if (bare) way(420f, 206f, 598f, 366f, thin = true) else way(284f, 392f, 596f, 392f, thin = true)
                }
            }
        }
        "veille" -> if (f.asleep) Drawing(listOf(Word(40f, 318f, s("veille"), quiet = true))) { pen ->
            with(pen) { screen(floatArrayOf(40f, 96f, 270f, 164f), false, null); big(175f, 178f, 2.6f) { moon() }; way(690f, 372f, 322f, 214f, off = true); screen(floatArrayOf(702f, 318f, 268f, 164f), true) }
        } else {
            val awake = on("eveille")
            Drawing(listOfNotNull(if (awake) null else Word(56f, 372f, s("veille"), quiet = true), Word(954f, 222f, s("reveil"), 1, true))) { pen ->
                with(pen) {
                    screen(PC, awake, if (awake) ({ w, h -> picture(2.5f, 2.5f, w - 5, h - 5) }) else null)
                    if (!awake) big(228f, 212f, 3f) { moon() }
                    way(598f, 344f, 412f, 236f); screen(TV, true) { _, _ -> solid(106f, 76f, 132f, 52f) }
                }
            }
        }
        "apps" -> {
            val a = at("ouvrir")
            val inside: DrawScope.(Pen) -> Unit = { pen -> with(pen) {
                if (a == 0) { repeat(3) { hollow(22f, 22f + it * 46, 28f, 28f) }; plain(10f, 186f, 324f, 10f) }
                else { box(2.5f, 2.5f, 339f, 201f, p.accent.copy(alpha = 0.26f)); repeat(4) { if (it == 0) solid(26f, 58f, 64f, 92f) else plain(26f + it * 76, 58f, 64f, 92f) } }
            } }
            Drawing(listOf(Word(56f, 372f, if (a == 0) s("rien") else word("ouvrir"), strong = true))) { pen -> with(pen) { screen(PC, true) { _, _ -> inside(pen) }; way(412f, 236f, 598f, 344f); screen(TV, true) { _, _ -> inside(pen) } } }
        }
        "invites" -> {
            val open = on("partage")
            Drawing(if (open) emptyList() else listOf(Word(954f, 400f, t.settings("guests.personne"), 1, quiet = true))) { pen ->
                with(pen) { screen(PC, true); if (open) { way(412f, 236f, 640f, 344f, off = true); big(724f, 330f, 5f) { person(false) } } else big(500f, 290f, 3f) { cross() } }
            }
        }
        "pret" -> {
            val open = on("pretok")
            val h = at("duree")
            val a = floatArrayOf(30f, 60f, 120f, 359.9f).getOrElse(h) { 60f }
            Drawing(listOf(Word(846f, 486f, word("duree"), 0, true))) { pen ->
                with(pen) {
                    screen(PC, open, null)
                    if (open) { big(228f, 213f, 4.4f) { key() }; way(412f, 236f, 560f, 322f, off = true) } else big(480f, 280f, 3f) { cross() }
                    big(626f, 330f, 5f) { person(false) }
                    drawCircle(p.muted, 96f, Offset(846f, 340f), style = Stroke(1.6f))
                    drawPath(Path().apply { moveTo(846f, 340f); lineTo(846f, 262f); arcTo(Rect(Offset(846f, 340f), 78f), -90f, a, false); close() }, p.accent)
                }
            }
        }
        "videos" -> {
            val n = intArrayOf(3, 6, 9, 14).getOrElse(at("gardervid")) { 14 }
            Drawing(listOf(Word(56f, 490f, word("gardervid"), strong = true), Word(954f, 490f, today, 1, quiet = true))) { pen ->
                with(pen) {
                    repeat(14) { i -> val h = 120f + intArrayOf(40, 110, 70)[i % 3] + (i % 5) * 14; val x = 56f + i * 65.2f; if (i < 14 - n) hollow(x, 430f - h, 46f, h) else if (i == 13) solid(x, 430f - h, 46f, h) else plain(x, 430f - h, 46f, h) }
                    drawLine(p.faint, Offset(56f, 446f), Offset(954f, 446f), 1.6f)
                }
            }
        }
        "maj" -> Drawing(listOfNotNull(f.station.takeIf { it.isNotEmpty() }?.let { Word(80f, 372f, "Station $it", strong = true) }, Word(932f, 206f, "Link ${f.link}", 1, true))) { pen -> with(pen) { way(328f, 230f, 690f, 340f) } }
        else -> Drawing(emptyList()) { pen -> with(pen) { screen(PC, true); screen(TV, true); way(412f, 236f, 598f, 344f) } }
    }
}
