package fr.leslignesclaires.kybernow.session

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.res.stringResource
import fr.leslignesclaires.kybernow.R
import fr.leslignesclaires.kybernow.core.Lend
import fr.leslignesclaires.kybernow.ui.LocalMotion
import fr.leslignesclaires.kybernow.ui.home.duration
import kotlinx.coroutines.delay

/*
 * La session d'emprunt, côté ami (docs/link-ui.md, « Prêt de l'ordinateur (KyberNow Share) », « L'ami ») : la barre et le
 * menu du téléviseur (« Prêté par {hôte} », le temps restant, « Rendre l'ordinateur » avec sa confirmation ; latence et
 * statistiques, son, souris et touches, manettes ; ni profil de la Station, ni réglages, ni presse-papiers), et la carte de
 * fin (« Vous pouvez revenir pendant 15 min. », « Revenir »).
 */

/**
 * « Encore 1 h 20 » (la fin prévue, ou celle du préavis : « Encore 2 min ») ou « Jusqu'à ce que {hôte} reprenne ». Le
 * temps avance de lui-même (chaque seconde pendant un préavis) ; sans animations (captures, essais), une seule fois.
 */
@Composable
internal fun lendTimeText(ui: SessionUi): String {
    val notice by ui.state.lendNotice.collectAsState()
    val at = Lend.endsAt(ui.lendUntil, notice) ?: return stringResource(R.string.lend_until_taken, ui.lender)
    val motion = LocalMotion.current
    val now by produceState(System.currentTimeMillis() / 1000, motion, at) {
        while (motion) {
            delay(if (notice != null) 1000 else 15_000)
            value = System.currentTimeMillis() / 1000
        }
    }
    return stringResource(R.string.lend_left, duration(Lend.roundUpToMinute((notice?.takeIf { it.at > 0 }?.let { Lend.noticeLeft(at, now) } ?: Lend.left(at, now)))))
}
