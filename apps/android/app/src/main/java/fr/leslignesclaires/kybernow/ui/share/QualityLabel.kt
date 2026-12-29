package fr.leslignesclaires.kybernow.ui.share

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.ShareQuality

/** Le nom d'une qualité demandée (docs/link-ui.md, « Qualité de l'image »). La qualité reçue est dite par le cœur. */
@Composable
fun qualityLabel(quality: ShareQuality): String = stringResource(qualityText(quality))

@StringRes
internal fun qualityText(quality: ShareQuality): Int = when (quality) {
    ShareQuality.AUTO -> R.string.share_quality_auto
    ShareQuality.HOST -> R.string.share_quality_host
    ShareQuality.P2160_60 -> R.string.share_quality_2160p60
    ShareQuality.P1080_60 -> R.string.share_quality_1080p60
    ShareQuality.P720_30 -> R.string.share_quality_720p30
}
