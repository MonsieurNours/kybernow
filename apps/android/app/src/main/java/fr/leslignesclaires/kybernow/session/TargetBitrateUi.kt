package fr.leslignesclaires.kybernow.session

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Native
import kotlin.math.roundToLong

/*
 * « Débit » des Statistiques (docs/link-ui.md, « Statistiques » ; apps/core/README.md, « Débit visé dans les
 * Statistiques ») : la courbe des 30 dernières secondes avec, au niveau du débit demandé à l'ordinateur, un trait du
 * débit visé ; dessous, la ligne « Débit visé » (“Target bitrate”) et le texte du cœur : « 42 / 60 Mbit/s · baissé,
 * réseau saturé », « 60 Mbit/s · Auto », « 80 Mbit/s · réglé à la main »… Rien du débit visé sans `target`.
 */

/** Le libellé du cœur ; sans bibliothèque native, celui de l'app (même texte). */
@Composable
internal fun targetBitrateLabel(): String {
    val fallback = stringResource(R.string.stats_target_bitrate)
    return remember { runCatching { Native.targetBitrateLabel() }.getOrNull() } ?: fallback
}

/**
 * Le texte du cœur (« 42 / 60 Mbit/s · baissé, réseau saturé ») ; sans bibliothèque native ou pour une raison inconnue,
 * les seuls Mbit/s (« 42 / 60 Mbit/s » quand il est sous celui du profil).
 */
internal fun targetBitrateText(t: TargetBitrate): String =
    runCatching { Native.targetBitrateText(t.bitrate, t.profile, t.reason) }.getOrNull()
        ?: run {
            fun m(v: Long) = (v / 1_000_000.0).roundToLong()
            if (t.profile > t.bitrate) "${m(t.bitrate)} / ${m(t.profile)} Mbit/s" else "${m(t.bitrate)} Mbit/s"
        }
