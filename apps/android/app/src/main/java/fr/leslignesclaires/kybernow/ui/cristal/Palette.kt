package fr.leslignesclaires.kybernow.ui.cristal

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import fr.leslignesclaires.kybernow.ui.KnTokens

/**
 * Les couleurs de la 0.90 dans un écran : le thème, la teinte de l'ordinateur, et les variantes posées sur son image
 * (docs/link-ui.md, « Matière »). Un écran ne lit que [LocalCristal] : ni valeur en dur, ni couleur du système.
 *
 * [overPicture] : posé sur la dernière image de l'ordinateur, les traits et les textes discrets sont plus francs.
 * [contrast] : l'appareil demande un contraste élevé, ni texte ni trait en demi-teinte.
 */
@Immutable
data class Cristal(val dark: Boolean, val tint: KnTokens.Tint = KnTokens.Tint.Spectre, val overPicture: Boolean = false, val contrast: Boolean = false) {
    private val p = KnTokens.palette(dark, tint)
    val background get() = p.background
    val band get() = p.band
    val surface get() = p.surface
    val relief get() = p.relief
    val choiceActive get() = p.choiceActive
    val line = if (contrast) p.text.copy(alpha = 0.6f) else if (overPicture) (if (dark) FROST else INK).copy(alpha = 0.16f) else p.line
    val lineStrong = if (contrast) p.text.copy(alpha = 0.8f) else if (overPicture) (if (dark) FROST.copy(alpha = 0.30f) else INK.copy(alpha = 0.26f)) else p.lineStrong
    val text get() = p.text
    val textSecond get() = if (contrast) p.text else p.textSecond
    val muted = if (contrast) p.text else if (overPicture) (if (dark) Color(0xFFC2CED3) else Color(0xFF3E4B55)) else p.muted
    val faint get() = if (contrast) p.text else p.faint
    val ok get() = p.ok
    val warn get() = p.warn
    val bad get() = p.bad
    val plaster get() = p.plaster
    val accent get() = p.accent
    val fill get() = p.fill
    val fillHover get() = p.fillHover
    val fillPress = mix(p.fill, Color.Black, 0.84f)
    val onFill get() = p.onFill
    val sheath get() = p.sheath
    val beam get() = p.beam

    /** Un voile du texte sur ce qui est dessous : survol, appui. */
    fun wash(part: Float) = p.text.copy(alpha = part)

    fun with(tint: KnTokens.Tint) = copy(tint = tint)

    /** Une surface posée par-dessus l'image (menu, feuille) : les couleurs d'origine reviennent. */
    val solid get() = if (overPicture) copy(overPicture = false) else this

    companion object {
        private val FROST = Color(0xFFE3EDF0)
        private val INK = Color(0xFF0B1117)
        const val HOVER = 0.08f
        const val PRESS = 0.15f

        /** `color-mix(in srgb, a part, b)`. */
        fun mix(a: Color, b: Color, part: Float) = Color(a.red * part + b.red * (1 - part), a.green * part + b.green * (1 - part), a.blue * part + b.blue * (1 - part), 1f)
    }
}

/** Une couleur translucide posée sur une autre, en une seule couleur opaque. */
fun Color.over(under: Color) = compositeOver(under)

val LocalCristal = staticCompositionLocalOf { Cristal(dark = true) }

/** Un écran de télévision : télécommande, trois mètres, toujours sombre. */
val LocalTv = staticCompositionLocalOf { false }

/** « Supprimer les animations » d'Android, suivi à tout moment. */
val LocalReduced = staticCompositionLocalOf { false }

/**
 * L'instant figé d'une animation, en millisecondes depuis son geste : vitrine des captures seulement
 * (tests/maquettes/vitrine/CONTRAT.md). `null` partout ailleurs ; [AT_REST] : tout est posé.
 */
val LocalFrozen = staticCompositionLocalOf<Double?> { null }
const val AT_REST = 100_000.0

/** Clair, sombre, ou comme le système : le choix de l'app (« Apparence »). */
enum class Appearance { SYSTEM, LIGHT, DARK }

/** Le thème de ce qui suit. Télé et session : [alwaysDark]. */
@Composable
fun CristalTheme(tint: KnTokens.Tint = KnTokens.Tint.Spectre, appearance: Appearance = Appearance.SYSTEM, alwaysDark: Boolean = false, overPicture: Boolean = false, content: @Composable () -> Unit) {
    val dark = alwaysDark || when (appearance) {
        Appearance.SYSTEM -> isSystemInDarkTheme()
        Appearance.LIGHT -> false
        Appearance.DARK -> true
    }
    Tinted(remember(dark, tint, overPicture) { Cristal(dark, tint, overPicture) }, content)
}

@Composable
fun Tinted(palette: Cristal, content: @Composable () -> Unit) = CompositionLocalProvider(LocalCristal provides palette, content = content)

/**
 * La télé se dessine sur 1920 × 1080 points, comme la maquette, quel que soit l'écran : une cote de la maquette s'écrit
 * telle quelle, et une box en 720p ou en 4K montre la même chose. La taille des textes choisie dans Android vaut toujours.
 */
@Composable
fun TvUnits(widthPx: Int, content: @Composable () -> Unit) {
    val here = LocalDensity.current
    val units = remember(widthPx, here.fontScale) { Density(widthPx / 1920f, here.fontScale) }
    CompositionLocalProvider(LocalDensity provides units, LocalTv provides true, content = content)
}
