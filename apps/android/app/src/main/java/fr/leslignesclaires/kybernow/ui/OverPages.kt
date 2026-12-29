package fr.leslignesclaires.kybernow.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.ImageBitmap
import fr.leslignesclaires.kybernow.ui.cristal.ReturnsFocus

/**
 * Ce qui s'ouvre par-dessus l'écran du moment, chacun sans l'autre : l'avis des Stations après une mise à jour de l'app
 * ([notice]), et le test du profil Auto ([test], docs/link-ui.md). [glacier] et [picture] : la teinte et la dernière image
 * de l'ordinateur testé.
 */
@Composable
fun OverPages(
    notice: StationNotice?, tasks: Map<String, StationTask>, noticeActions: StationNoticeActions,
    test: AutoTestState?, testActions: (AutoTestState) -> AutoTestActions, glacier: Boolean = false, picture: ImageBitmap? = null, live: Boolean = true,
) {
    ReturnsFocus(notice != null)
    if (notice != null) StationNoticePanel(notice, tasks, noticeActions)
    ReturnsFocus(test != null)
    if (test != null) AutoTestPanel(test, testActions(test), if (glacier) KnTokens.Tint.Glacier else KnTokens.Tint.Spectre, picture, live)
}
