package fr.leslignesclaires.kybernow.ui.settings

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.google.zxing.BarcodeFormat
import com.google.zxing.EncodeHintType
import com.google.zxing.qrcode.QRCodeWriter
import fr.leslignesclaires.kybernow.core.AccountSummary
import fr.leslignesclaires.kybernow.core.ShortcutSection
import fr.leslignesclaires.kybernow.ui.KnTokens
import fr.leslignesclaires.kybernow.ui.KnTokens.Icons
import fr.leslignesclaires.kybernow.ui.cristal.CutShape
import fr.leslignesclaires.kybernow.ui.cristal.KText
import fr.leslignesclaires.kybernow.ui.cristal.KnStyle
import fr.leslignesclaires.kybernow.ui.cristal.LocalCristal
import fr.leslignesclaires.kybernow.ui.cristal.Mark
import fr.leslignesclaires.kybernow.ui.cristal.MiniBlock
import fr.leslignesclaires.kybernow.ui.cristal.Picto
import fr.leslignesclaires.kybernow.ui.cristal.Wrap
import fr.leslignesclaires.kybernow.ui.cristal.ground
import fr.leslignesclaires.kybernow.ui.cristal.texts

/*
 * Ce que les réglages de l'app montrent en plus de leurs lignes : à la télé, une carte à droite par rubrique ; au
 * téléphone, ce qui est en tête de la page (docs/refonte-0.90/REGLAGES.md).
 */

/** La teinte d'un compte : une par rang, comme les blocs de l'accueil. */
internal fun accountTint(i: Int) = if (i % 2 == 0) KnTokens.Tint.Spectre else KnTokens.Tint.Glacier

/** Une carte de la télé, à la place de l'aperçu. */
@Composable
internal fun TvCard(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val p = LocalCristal.current
    Box(modifier.fillMaxSize().drawBehind {
        // Le dégradé à 135° de la maquette, jusqu'à 58 % de sa course.
        val half = (size.width + size.height) / 4
        val c = Offset(size.width / 2, size.height / 2)
        drawRect(p.band)
        drawRect(Brush.linearGradient(0f to lerp(p.band, p.plaster, 0.11f), 0.58f to p.band, start = c - Offset(half, half), end = c + Offset(half, half)))
    }, content = content)
}

@Composable
private fun BoxScope.CardColumn(content: @Composable ColumnScope.() -> Unit) = Column(Modifier.align(Alignment.CenterStart).fillMaxWidth().padding(horizontal = 60.dp), content = content)

private fun Modifier.above(line: Color, width: Dp = 2.dp) = drawBehind { drawRect(line, size = Size(size.width, width.toPx())) }

/** Un titre et ses lignes : ce que la télé sait faire, les touches. */
@Composable
internal fun TvFacts(title: String, rows: List<Pair<String, String>>) = TvCard {
    val p = LocalCristal.current
    CardColumn {
        KText(title, KnStyle(false, 640, 125f, 42f, 1.06f), Modifier.padding(bottom = 26.dp), title = true)
        rows.forEach { (k, v) ->
            Row(Modifier.fillMaxWidth().above(p.line).padding(vertical = 15.dp).padding(top = 2.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(30.dp), Alignment.CenterVertically) {
                KText(k, KnStyle.body(28f, leading = 1.35f), color = p.muted, maxLines = 1)
                KText(v, KnStyle.body(28f, 560, 1.35f), Modifier.weight(1f), align = 1, maxLines = 1, fit = true)
            }
        }
    }
}

@Composable
internal fun TvAccounts(accounts: List<AccountSummary>, none: String) = TvCard {
    val p = LocalCristal.current
    val t = texts()
    CardColumn {
        KText(t.settings("tv.comptes.0"), KnStyle(false, 640, 125f, 42f, 1.06f), Modifier.padding(bottom = 26.dp), title = true)
        if (accounts.isEmpty()) KText(none, KnStyle.body(28f, leading = 1.35f), Modifier.fillMaxWidth().above(p.line).padding(vertical = 24.dp))
        // Deux tiennent sous le titre ; les autres sont dans la liste, à gauche.
        accounts.take(2).forEachIndexed { i, a ->
            Row(Modifier.fillMaxWidth().above(p.line).padding(vertical = 17.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(28.dp), Alignment.CenterVertically) {
                MiniBlock(100.dp, tint = accountTint(i))
                Column(Modifier.weight(1f)) {
                    KText(a.displayName, KnStyle.body(32f, 620, 1.35f), maxLines = 1, fit = true)
                    KText(a.email.ifBlank { a.relayLabel }, KnStyle.body(28f, leading = 1.35f), color = p.muted, maxLines = 1, fit = true)
                }
            }
        }
        KText(t.settings("tv.comptes.1"), KnStyle.body(28f, leading = 1.35f), Modifier.padding(top = 22.dp).widthIn(max = 840.dp), p.muted)
    }
}

/** « Bonsoir » : l'accueil dans la langue choisie. */
@Composable
internal fun TvHello() = TvCard {
    val t = texts()
    CardColumn {
        MiniBlock(190.dp, Modifier.offset(x = (-14).dp, y = (-10).dp))
        KText(t.settings("tv.langue.0"), KnStyle(false, 640, 125f, 76f, 1.06f), Modifier.padding(top = 4.dp, bottom = 8.dp), title = true)
        KText(t.settings("tv.langue.1"), KnStyle.body(34f, leading = 1.35f), color = LocalCristal.current.muted)
    }
}

@Composable
internal fun TvAbout(version: String) = TvCard {
    Column(Modifier.align(Alignment.Center), horizontalAlignment = Alignment.CenterHorizontally) {
        Mark(210.dp, Modifier.padding(bottom = 34.dp))
        KText("KyberNow Link", KnStyle(false, 640, 125f, 52f, 1.06f), Modifier.padding(bottom = 6.dp), title = true)
        KText(version, KnStyle.mono(30f, leading = 1.35f), color = LocalCristal.current.muted)
    }
}

/** Ce que le journal contient, et ce qui n'y est jamais. */
@Composable
internal fun TvJournalInside() = TvCard {
    val t = texts()
    val p = LocalCristal.current
    val list = @Composable { title: String, lines: List<String>, icon: String, color: Color, m: Modifier ->
        Column(m) {
            Box(Modifier.heightIn(min = 68.dp).padding(bottom = 14.dp), Alignment.BottomStart) { KText(title, KnStyle(false, 640, 125f, 32f, 1.06f), title = true, maxLines = 2, fit = true) }
            lines.forEach { l ->
                Row(Modifier.fillMaxWidth().above(p.line).padding(top = 16.dp, bottom = 14.dp), Arrangement.spacedBy(16.dp)) {
                    Picto(icon, 35.6.dp, Modifier.padding(top = 3.dp), color)
                    KText(l, KnStyle.body(27f, leading = 1.28f), Modifier.weight(1f), wrap = Wrap.Plain)
                }
            }
        }
    }
    Row(Modifier.align(Alignment.CenterStart).fillMaxWidth().padding(horizontal = 54.dp), Arrangement.spacedBy(54.dp)) {
        list(t.settings("tv.endDates.whatTheLogContains"), (0..3).map { t.settings("tv.endDates.oui.$it") }, Icons.ok, p.ok, Modifier.weight(1.25f))
        list(t.settings("tv.endDates.neverInIt"), (0..2).map { t.settings("tv.endDates.refused.$it") }, Icons.non, p.bad, Modifier.weight(1f))
    }
}

/** Un grand signe au milieu de la carte : ouvert sur le téléphone, expiré, relais muet. */
@Composable
internal fun TvSign(icon: String, warns: Boolean, done: Boolean = false) = TvCard {
    val p = LocalCristal.current
    Box(Modifier.align(Alignment.Center), Alignment.Center) {
        Picto(icon, 303.dp, color = if (warns) p.warn else p.textSecond, stroke = 1f)
        if (done) Picto(Icons.ok, 111.dp, Modifier.offset(y = (-14).dp), p.ok, stroke = 2.4f)
    }
}

/** Un QR code net à toute taille ; nul : le texte n'en a pas. */
@Composable
internal fun rememberQr(text: String): ImageBitmap? = remember(text) {
    runCatching {
        val m = QRCodeWriter().encode(text, BarcodeFormat.QR_CODE, 0, 0, mapOf(EncodeHintType.MARGIN to 2))
        val px = IntArray(m.width * m.height) { i -> if (m.get(i % m.width, i / m.width)) 0xFF05070A.toInt() else -1 }
        android.graphics.Bitmap.createBitmap(px, m.width, m.height, android.graphics.Bitmap.Config.ARGB_8888).asImageBitmap()
    }.getOrNull()
}

/** [text] nul : le journal se prépare, un QR code sans contenu tient la place. */
@Composable
internal fun TvQr(text: String?, label: String, under: String) = TvCard {
    val qr = rememberQr(text ?: "KyberNow")
    Column(Modifier.align(Alignment.Center), Arrangement.spacedBy(22.dp), Alignment.CenterHorizontally) {
        if (qr != null) Image(qr, if (text != null) label else null, Modifier.size(420.dp).alpha(if (text != null) 1f else 0.1f).clip(CutShape(18.dp)), filterQuality = FilterQuality.None)
        if (under.isNotEmpty()) KText(under, KnStyle.mono(27f, leading = 1.35f), color = LocalCristal.current.muted)
    }
}

// Au téléphone et à la tablette

/** En tête d'« À propos ». */
@Composable
internal fun AboutLead(version: String) {
    val p = LocalCristal.current
    Row(Modifier.fillMaxWidth().drawBehind { drawRect(p.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(top = 6.dp, bottom = 23.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(22.dp), Alignment.CenterVertically) {
        Mark(84.dp)
        Column(Modifier.weight(1f)) {
            KText("KyberNow Link", KnStyle(false, 620, 118f, 26f, 1.45f, -0.02f), title = true, maxLines = 1, fit = true)
            KText(version, KnStyle.mono(13.76f, leading = 1.45f))
        }
    }
}

/** Ce que l'appareil décode : un voyant par format ; absent, il ne le sait pas. */
@Composable
internal fun Decodes(device: Pair<String, String>, formats: List<Triple<String, String, Boolean>>) {
    val t = texts()
    val p = LocalCristal.current
    val wide = LocalTablet.current && LocalPageWidth.current / androidx.compose.ui.platform.LocalDensity.current.fontScale >= 640f
    val words = @Composable { m: Modifier ->
        Column(m) {
            KText(t.settings("app.decode", "lemoi" to thisDevice(true)), KnStyle(false, 620, 106f, 16.5f, 1.25f), title = true)
            KText(t.settings("app.decodeT"), KnStyle.body(15f), Modifier.padding(top = 4.dp, bottom = 10.dp), p.muted, wrap = Wrap.Plain)
            Row(Modifier.fillMaxWidth().heightIn(min = 46.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(16.dp), Alignment.CenterVertically) {
                KText(device.first, KnStyle.body(15.5f), Modifier.weight(1f), p.muted)
                KText(device.second, KnStyle.body(15.5f), Modifier.widthIn(max = 230.dp), align = 1)
            }
        }
    }
    val grid = @Composable { m: Modifier ->
        Column(m.ground(p.surface, CutShape(14.dp), p.line)) {
            formats.chunked(2).forEachIndexed { y, line ->
                Row(Modifier.fillMaxWidth().then(if (y > 0) Modifier.above(p.line, 1.dp) else Modifier).drawBehind { drawRect(p.line, Offset(size.width / 2, 0f), Size(1.dp.toPx(), size.height)) }) {
                    line.forEach { (name, says, on) ->
                        Row(Modifier.weight(1f).heightIn(min = 79.dp).padding(horizontal = 18.dp, vertical = 16.dp).semantics(mergeDescendants = true) {}, Arrangement.spacedBy(14.dp)) {
                            Spacer(Modifier.padding(top = 7.dp).size(10.dp).ground(if (on) p.ok else Color.Transparent, CutShape(2.dp), if (on) p.ok else p.faint))
                            Column { KText(name, KnStyle.body(17f, 620, 1.45f)); KText(says, KnStyle.body(14.5f), Modifier.padding(top = 2.dp), p.muted) }
                        }
                    }
                    if (line.size == 1) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
    val end = Modifier.fillMaxWidth().drawBehind { drawRect(p.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(bottom = 19.dp)
    if (wide) Row(end, Arrangement.spacedBy(36.dp)) { words(Modifier.weight(1f)); grid(Modifier.weight(0.92f)) }
    else Column(end, Arrangement.spacedBy(16.dp)) { words(Modifier); grid(Modifier) }
}

/** « Tenez Ctrl + Alt + Maj, puis : » et ses touches ; une ligne qui se fait autrement garde ses mots. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun KeysLead(s: ShortcutSection) {
    val t = texts()
    val p = LocalCristal.current
    val held = heldKeys(s.rows.map { it.keys })
    val (keys, others) = s.rows.partition { held.isNotEmpty() && it.keys.startsWith(held) && it.keys.length - held.length <= 6 }
    val columns = if (LocalTablet.current && LocalPageWidth.current / androidx.compose.ui.platform.LocalDensity.current.fontScale >= 640f) 2 else 1
    Column(Modifier.fillMaxWidth()) {
        if (keys.isNotEmpty()) KText(t.settings("app.avecT").replace("⌃ ⌥ ⌘", held.removeSuffix("+").replace("+", " + ")), KnStyle(false, 600, 112f, 20f, 1.45f), Modifier.padding(bottom = 10.dp), title = true)
        val rows = keys.map { it to true } + others.map { it to false }
        Column(Modifier.fillMaxWidth().above(p.line, 1.dp).padding(bottom = 6.dp)) {
            rows.chunked(columns).forEach { line ->
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(40.dp)) {
                    line.forEach { (r, cap) ->
                        Row(
                            Modifier.weight(1f).heightIn(min = 58.dp).drawBehind { drawRect(p.line, Offset(0f, size.height - 1.dp.toPx()), Size(size.width, 1.dp.toPx())) }.padding(vertical = 8.dp).semantics(mergeDescendants = true) {},
                            Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
                        ) {
                            if (cap) r.keys.removePrefix(held).split(Regex(" (?:ou|or) ")).forEach { KeyCap(it) }
                            KText(r.action, KnStyle.body(16f), Modifier.weight(1f))
                            if (!cap) KText(r.keys, KnStyle.body(15f), Modifier.weight(1f), p.muted, align = 1)
                        }
                    }
                    if (line.size < columns) Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

/** Les touches tenues avant celle qui change : « Ctrl+Alt+Maj+ », celles de la plupart des lignes. */
internal fun heldKeys(all: List<String>): String =
    all.mapNotNull { k -> Regex("""^((?:Ctrl|Alt|Maj|Shift|Win)\+)+""").find(k)?.value }.groupingBy { it }.eachCount().filter { it.value > 1 }.maxByOrNull { it.value }?.key.orEmpty()

@Composable
private fun KeyCap(key: String) {
    val p = LocalCristal.current
    Box(
        Modifier.size(width = if (key.length > 1) (24 + key.length * 9.6f).coerceAtLeast(38f).dp else 38.dp, height = 38.dp).ground(p.choiceActive, CutShape(7.dp), p.lineStrong)
            .drawBehind { drawRect(p.line, Offset(3.dp.toPx(), size.height - 4.dp.toPx()), Size(size.width - 6.dp.toPx(), 3.dp.toPx())) }.padding(bottom = 1.dp),
        Alignment.Center,
    ) { KText(key, KnStyle.mono(16f, 500, 1f), maxLines = 1) }
}
